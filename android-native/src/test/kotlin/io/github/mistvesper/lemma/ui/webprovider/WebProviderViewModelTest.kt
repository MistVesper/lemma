package io.github.mistvesper.lemma.ui.webprovider

import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.sampleWebProvider
import io.github.mistvesper.lemma.core.UpdateWebProviderRequest
import io.github.mistvesper.lemma.core.WebFunction
import io.github.mistvesper.lemma.core.WebProvider
import io.github.mistvesper.lemma.core.WebProviderKind
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.ui.components.SaveStatus
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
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
        viewModel.autoSave.commit()
        advanceUntilIdle()

        assertEquals("sk-new", viewModel.apiKey("exa"))
        assertFalse(viewModel.hasUnsavedKey("exa"))
        assertEquals(
            Call(
                "updateWebProvider",
                UpdateWebProviderRequest(id = "exa", apiKey = "sk-new", enabled = null),
            ),
            api.calls.last(),
        )
        assertEquals("sk-new", viewModel.providers.single { it.id == "exa" }.apiKey)

        viewModel.setApiKey("exa", "")
        assertTrue(viewModel.hasUnsavedKey("exa"))
        viewModel.autoSave.commit()
        advanceUntilIdle()

        assertEquals("", viewModel.apiKey("exa"))
        assertEquals("", viewModel.providers.single { it.id == "exa" }.apiKey)
        assertEquals(
            Call(
                "updateWebProvider",
                UpdateWebProviderRequest(id = "exa", apiKey = "", enabled = null),
            ),
            api.calls.last(),
        )
    }

    @Test
    fun unchangedKeysDoNotCallTheService() = runTest {
        val viewModel = viewModel()
        advanceUntilIdle()
        viewModel.autoSave.commit()
        viewModel.setApiKey("deepseek", "   ")
        viewModel.autoSave.commit()
        advanceUntilIdle()
        assertEquals(0, api.calls.count { it.name == "updateWebProvider" })
        assertFalse(viewModel.hasUnsavedKey("deepseek"))
        assertFalse(viewModel.hasUnsavedKey("missing"))
    }

    @Test
    fun aFailedKeySaveKeepsTheDraftAndCanBeDiscarded() = runTest {
        api.onUpdateWebProvider = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()
        advanceUntilIdle()
        viewModel.setApiKey("deepseek", "sk-new")
        viewModel.autoSave.commit()
        advanceUntilIdle()

        assertEquals("sk-new", viewModel.apiKey("deepseek"))
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
        viewModel.autoSave.discard()
        assertFalse(viewModel.hasUnsavedKey("deepseek"))
        assertEquals("", viewModel.apiKey("missing"))
    }

    @Test
    fun enablingRequiresAKeyExceptForNative() = runTest {
        val viewModel = viewModel()
        advanceUntilIdle()

        viewModel.setEnabled("deepseek", true)
        viewModel.setEnabled("missing", true)
        advanceUntilIdle()
        assertEquals(0, api.calls.count { it.name == "updateWebProvider" })
        assertFalse(viewModel.providers.single { it.id == "deepseek" }.enabled)

        viewModel.setEnabled("exa", true)
        viewModel.setEnabled("native", false)
        advanceUntilIdle()
        viewModel.setEnabled("native", true)
        advanceUntilIdle()
        assertTrue(viewModel.providers.single { it.id == "exa" }.enabled)
        assertTrue(viewModel.providers.single { it.id == "native" }.enabled)
        assertEquals(
            listOf(
                Call(
                    "updateWebProvider",
                    UpdateWebProviderRequest(id = "exa", apiKey = null, enabled = true),
                ),
                Call(
                    "updateWebProvider",
                    UpdateWebProviderRequest(id = "native", apiKey = null, enabled = false),
                ),
                Call(
                    "updateWebProvider",
                    UpdateWebProviderRequest(id = "native", apiKey = null, enabled = true),
                ),
            ),
            api.calls.filter { it.name == "updateWebProvider" },
        )
    }

    @Test
    fun enablingSavesTheTypedKeyFirstAndStopsWhenItIsRefused() = runTest {
        val viewModel = viewModel()
        advanceUntilIdle()
        val answer = api.onUpdateWebProvider
        api.onUpdateWebProvider = { throw ServiceException(engineDisconnectedFailure()) }
        viewModel.setApiKey("deepseek", " sk-ds ")
        assertTrue(viewModel.canEnable("deepseek"))
        viewModel.setEnabled("deepseek", true)
        advanceUntilIdle()
        val key = UpdateWebProviderRequest(id = "deepseek", apiKey = "sk-ds", enabled = null)
        assertEquals(1, api.calls.count { it.name == "updateWebProvider" })

        api.onUpdateWebProvider = answer
        viewModel.setEnabled("deepseek", true)
        advanceUntilIdle()

        assertEquals(
            listOf(key, key, UpdateWebProviderRequest("deepseek", apiKey = null, enabled = true)),
            api.calls.filter { it.name == "updateWebProvider" }.map { it.args.single() },
        )
        assertTrue(viewModel.providers.single { it.id == "deepseek" }.enabled)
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
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
    }

    @Test
    fun movesSendTheCompleteOrderAndStoreTheReturnedProviders() = runTest {
        api.onSetWebProviderOrder = { function, ids ->
            stored.map {
                when (function) {
                    WebFunction.SEARCH -> it.copy(searchRank = ids.indexOf(it.id))
                    else -> it.copy(fetchRank = ids.indexOf(it.id))
                }
            }
        }
        val viewModel = viewModel()
        advanceUntilIdle()

        viewModel.move(WebFunction.SEARCH, "exa", -1)
        advanceUntilIdle()
        assertEquals(
            Call(
                "setWebProviderOrder",
                WebFunction.SEARCH,
                listOf("exa", "deepseek"),
            ),
            api.calls.last(),
        )
        assertEquals(listOf("exa", "deepseek"), viewModel.searchProviders.map { it.id })

        viewModel.move(WebFunction.FETCH, "native", -1)
        advanceUntilIdle()
        assertEquals(
            Call(
                "setWebProviderOrder",
                WebFunction.FETCH,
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

        viewModel.move(WebFunction.SEARCH, "missing", 1)
        viewModel.move(WebFunction.SEARCH, "deepseek", -1)
        viewModel.move(WebFunction.FETCH, "native", 1)
        advanceUntilIdle()

        assertEquals(0, api.calls.count { it.name == "setWebProviderOrder" })
    }

    @Test
    fun aRefusedMoveStaysUntilItIsDiscarded() = runTest {
        api.onSetWebProviderOrder = { _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()
        advanceUntilIdle()

        viewModel.move(WebFunction.SEARCH, "exa", -1)
        advanceUntilIdle()
        assertEquals(listOf("exa", "deepseek"), viewModel.searchProviders.map { it.id })
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())

        viewModel.autoSave.discard()
        assertEquals(listOf("deepseek", "exa"), viewModel.searchProviders.map { it.id })
        assertFalse(viewModel.autoSave.hasUnsaved)
    }

    @Test
    fun quickMovesBuildOnEachOther() = runTest {
        val viewModel = viewModel()
        advanceUntilIdle()

        viewModel.move(WebFunction.FETCH, "native", -1)
        viewModel.move(WebFunction.FETCH, "native", -1)
        advanceUntilIdle()

        assertEquals(
            Call("setWebProviderOrder", WebFunction.FETCH, listOf("native", "deepseek", "exa")),
            api.calls.last(),
        )
    }
}

/** Why the last saves failed. */
private fun WebProviderViewModel.failures() =
    (autoSave.queue.status as? SaveStatus.Failed)?.causes?.values.orEmpty().toList()

private fun native() =
    sampleWebProvider("native", WebProviderKind.NATIVE, "Native", enabled = true) {
        copy(fetchRank = 2)
    }

private fun exa() =
    sampleWebProvider("exa", WebProviderKind.EXA, "Exa", enabled = false) {
        copy(apiKey = "sk-exa", searchRank = 1, fetchRank = 1)
    }

private fun deepSeek() =
    sampleWebProvider("deepseek", WebProviderKind.DEEP_SEEK, "DeepSeek", enabled = false)

private fun WebProvider.patched(req: UpdateWebProviderRequest): WebProvider {
    val key = req.apiKey
    val withKey =
        if (key != null) {
            copy(apiKey = key, enabled = if (key.isEmpty()) false else enabled)
        } else {
            this
        }
    val enabledValue = req.enabled
    return if (enabledValue != null) withKey.copy(enabled = enabledValue) else withKey
}
