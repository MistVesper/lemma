package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.gen.lemma.v1.ModelTemplate
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.UpdateProviderRequest
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.model
import io.github.mistvesper.gen.lemma.v1.providerModelsPatch
import io.github.mistvesper.gen.lemma.v1.updateProviderRequest
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.SAMPLE_MODEL_TEMPLATE
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import io.github.mistvesper.lemma.client.newModel
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.errorText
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
class ProviderDetailViewModelTest {

    private val stored = sampleProvider("openai", "gpt-4o", "gpt-4o-mini")
    private val api = FakeLemmaApi().apply { onUpdateProvider = { req -> stored.applied(req) } }
    private val changes = mutableListOf<Provider>()
    private val deletions = mutableListOf<String>()

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(StandardTestDispatcher())
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private fun viewModel(modelTemplate: ModelTemplate? = SAMPLE_MODEL_TEMPLATE) =
        ProviderDetailViewModel(
            api,
            stored,
            modelTemplate,
            { changes += it },
            { deletions += it },
        )

    @Test
    fun savingSendsOnlyTheChangedConnectionFieldsAndClearsKeys() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()
        assertEquals("sk-test", viewModel.apiKey)
        assertFalse(viewModel.dirty)

        viewModel.apiKey = " sk-test "
        assertFalse(viewModel.dirty)

        viewModel.baseUrl = " https://proxy.example.com/v1/ "
        assertTrue(viewModel.dirty)
        viewModel.save()
        advanceUntilIdle()

        val expectedUrl = updateProviderRequest {
            id = "openai"
            baseUrl = "https://proxy.example.com/v1/"
        }
        assertEquals(listOf(Call("updateProvider", expectedUrl)), api.calls)
        assertEquals("https://proxy.example.com/v1/", viewModel.baseUrl)
        assertFalse(viewModel.dirty)
        assertEquals(listOf(viewModel.provider), changes)

        viewModel.apiKey = " sk-rotated "
        assertTrue(viewModel.dirty)
        viewModel.save()
        advanceUntilIdle()

        val expectedKey = updateProviderRequest {
            id = "openai"
            apiKey = "sk-rotated"
        }
        assertEquals(Call("updateProvider", expectedKey), api.calls.last())
        assertEquals("sk-rotated", viewModel.apiKey)
        assertFalse(viewModel.dirty)

        viewModel.apiKey = "  "
        assertTrue(viewModel.dirty)
        viewModel.save()
        advanceUntilIdle()

        val expectedClear = updateProviderRequest {
            id = "openai"
            apiKey = ""
        }
        assertEquals(Call("updateProvider", expectedClear), api.calls.last())
        assertEquals("", viewModel.apiKey)
        assertFalse(viewModel.dirty)
    }

    @Test
    fun aBaseUrlWithoutAnHttpSchemeCannotBeSaved() = runTest {
        val viewModel = viewModel()

        viewModel.baseUrl = "api.example.com"
        viewModel.save()
        advanceUntilIdle()

        assertTrue(viewModel.dirty)
        assertFalse(viewModel.baseUrlValid)
        assertEquals(emptyList(), api.calls)
    }

    @Test
    fun discardingRestoresStoredKeyAndConnectionFields() = runTest {
        val viewModel = viewModel()
        viewModel.apiKey = "sk-2"
        viewModel.apiPath = "/v2/chat"

        viewModel.discardEdits()

        assertEquals("sk-test", viewModel.apiKey)
        assertEquals("", viewModel.apiPath)
        assertFalse(viewModel.dirty)
    }

    @Test
    fun aRejectedToggleRevertsTheEnabledFlag() = runTest {
        val gate = CompletableDeferred<Unit>()
        api.onUpdateProvider = {
            gate.await()
            throw ServiceException(ServiceFailure.Network)
        }
        val viewModel = viewModel()

        viewModel.setEnabled(false)
        advanceUntilIdle()
        assertFalse(viewModel.provider.enabled)
        gate.complete(Unit)
        advanceUntilIdle()

        assertTrue(viewModel.provider.enabled)
        assertEquals(errorText(ServiceFailure.Network), viewModel.error)
        assertEquals(listOf(false, true), changes.map { it.enabled })

        api.onUpdateProvider = { req -> stored.applied(req) }
        viewModel.setEnabled(false)
        advanceUntilIdle()
        assertFalse(viewModel.provider.enabled)
    }

    @Test
    fun aRejectedToggleKeepsTheKeySavedWhileItRan() = runTest {
        val toggleGate = CompletableDeferred<Unit>()
        var current = stored
        api.onUpdateProvider = { req ->
            if (req.hasEnabled()) {
                toggleGate.await()
                throw ServiceException(ServiceFailure.Network)
            }
            current.applied(req).also { current = it }
        }
        val viewModel = viewModel()

        viewModel.setEnabled(false)
        advanceUntilIdle()
        viewModel.apiKey = "sk-new"
        viewModel.save()
        advanceUntilIdle()
        toggleGate.complete(Unit)
        advanceUntilIdle()

        assertEquals("sk-new" to true, viewModel.provider.apiKey to viewModel.provider.enabled)
    }

    @Test
    fun modelsAreAddedFirstOnceWithToolCallingAndRemovedAtOnceSerialized() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.addModel(" o3 ")
        viewModel.addModel("gpt-4o")
        viewModel.addModel(" ")
        viewModel.removeModel("gpt-4o-mini")
        advanceUntilIdle()

        assertEquals(listOf("o3", "gpt-4o"), viewModel.provider.modelsList.map { it.id })
        assertEquals(
            listOf(
                Call("updateProvider", modelsPatchRequest("o3", "gpt-4o", "gpt-4o-mini")),
                Call("updateProvider", modelsPatchRequest("o3", "gpt-4o")),
            ),
            api.calls,
        )
        assertTrue(viewModel.provider.modelsList.all { it.capabilities.tools })
    }

    @Test
    fun aProviderFormatWithoutATemplateAddsBareEnabledModels() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel(modelTemplate = null)

        viewModel.addModel("o3")
        advanceUntilIdle()

        assertEquals(
            model {
                id = "o3"
                name = "o3"
                enabled = true
            },
            viewModel.provider.modelsList.first(),
        )
    }

    @Test
    fun toolCallingTogglePreservesExistingModelParams() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.setToolCalling("gpt-4o", false)
        advanceUntilIdle()

        val withoutTools = SAMPLE_MODEL_TEMPLATE.copy {
            capabilities = capabilities.copy { tools = false }
        }
        val expected =
            listOf(newModel("gpt-4o", withoutTools), newModel("gpt-4o-mini", SAMPLE_MODEL_TEMPLATE))
        assertEquals(expected, viewModel.provider.modelsList)
        assertEquals(
            listOf(
                Call(
                    "updateProvider",
                    updateProviderRequest {
                        id = "openai"
                        models = providerModelsPatch { models.addAll(expected) }
                    },
                )
            ),
            api.calls,
        )
    }

    @Test
    fun aRejectedToolCallingChangeRestoresTheModels() = runTest {
        api.onUpdateProvider = { throw ServiceException(ServiceFailure.Network) }
        val viewModel = viewModel()

        viewModel.setToolCalling("gpt-4o", false)
        advanceUntilIdle()

        assertTrue(viewModel.provider.modelsList.all { it.capabilities.tools })
        assertEquals(errorText(ServiceFailure.Network), viewModel.error)
    }

    @Test
    fun fetchingUsesTheStoredProviderAndIsGatedWhileDirtyOrFetching() = runTest {
        val reply = CompletableDeferred<List<String>>()
        api.onFetchModels = { reply.await() }
        val viewModel = viewModel()

        viewModel.apiKey = " sk-2 "
        viewModel.fetchModels()
        advanceUntilIdle()
        assertEquals(emptyList(), api.calls)
        assertNull(viewModel.fetched)

        viewModel.discardEdits()
        viewModel.fetchModels()
        viewModel.fetchModels()
        advanceUntilIdle()
        reply.complete(listOf("gpt-4o", "o3"))
        advanceUntilIdle()

        assertEquals(listOf("gpt-4o", "o3"), viewModel.fetched)
        assertEquals(listOf(Call("fetchModels", "openai")), api.calls)
    }

    @Test
    fun pickedFetchedModelsAreAppendedWithoutDuplicates() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.addFetched(listOf("gpt-4o", "o3"))
        advanceUntilIdle()

        assertNull(viewModel.fetched)
        assertEquals(
            listOf("gpt-4o", "gpt-4o-mini", "o3"),
            viewModel.provider.modelsList.map { it.id },
        )
        assertTrue(viewModel.provider.modelsList.last().capabilities.tools)
    }

    @Test
    fun theCheckUsesTheStoredProviderAndIsGatedWhileDirty() = runTest {
        api.onCheckProvider = { _, model -> if (model == "gpt-4o") "" else "upstream 401" }
        val viewModel = viewModel()

        viewModel.check()
        advanceUntilIdle()
        assertEquals(CheckResult.Passed, viewModel.checkResult)

        viewModel.apiKey = "sk-wrong"
        assertNull(viewModel.checkResult)
        viewModel.pickedCheckModel = "gpt-4o-mini"
        viewModel.check()
        advanceUntilIdle()
        assertEquals(listOf(Call("checkProvider", "openai", "gpt-4o")), api.calls)

        viewModel.discardEdits()
        viewModel.check()
        advanceUntilIdle()
        assertEquals(CheckResult.Failed(UiText.Raw("upstream 401")), viewModel.checkResult)
        assertEquals(Call("checkProvider", "openai", "gpt-4o-mini"), api.calls.last())

        viewModel.apiKey = "sk-rotated"
        viewModel.save()
        advanceUntilIdle()
        assertNull(viewModel.checkResult)
    }

    @Test
    fun aBlankNameSavesTheProviderId() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.openSettings()
        assertFalse(viewModel.nameChanged)
        viewModel.nameDraft = "Work"
        viewModel.saveName()
        advanceUntilIdle()
        viewModel.openSettings()
        viewModel.nameDraft = "  "
        assertTrue(viewModel.nameChanged)
        viewModel.saveName()
        advanceUntilIdle()

        assertNull(viewModel.nameDraft)
        assertEquals(listOf("Work", "openai"), changes.map { it.name })
    }

    @Test
    fun deletingReportsTheProviderOnlyOnceTheServiceDeletesIt() = runTest {
        api.onDeleteProvider = { throw ServiceException(ServiceFailure.ProviderNotFound) }
        val viewModel = viewModel()

        viewModel.delete()
        advanceUntilIdle()
        assertEquals(emptyList(), deletions)
        assertEquals(errorText(ServiceFailure.ProviderNotFound), viewModel.error)

        api.onDeleteProvider = {}
        viewModel.delete()
        advanceUntilIdle()

        assertEquals(listOf("openai"), deletions)
    }

    @Test
    fun savingWaitsForAnEditAndSendsOnceAtATime() = runTest {
        val viewModel = viewModel()

        viewModel.save()
        viewModel.apiPath = " /v2/chat "
        viewModel.save()
        viewModel.save()
        advanceUntilIdle()

        val expected = updateProviderRequest {
            id = "openai"
            apiPath = "/v2/chat"
        }
        assertEquals(listOf(Call("updateProvider", expected)), api.calls)
    }

    @Test
    fun failedRequestsShowTheirReason() = runTest {
        api.onUpdateProvider = { throw ServiceException(ServiceFailure.Network) }
        api.onFetchModels = { throw ServiceException(ServiceFailure.Timeout) }
        api.onCheckProvider = { _, _ -> throw ServiceException(ServiceFailure.Network) }
        val viewModel = viewModel()

        viewModel.baseUrl = "https://proxy.example.com/v1"
        viewModel.save()
        advanceUntilIdle()
        assertEquals(errorText(ServiceFailure.Network), viewModel.error)
        assertTrue(viewModel.dirty)

        viewModel.discardEdits()
        viewModel.fetchModels()
        advanceUntilIdle()
        assertEquals(errorText(ServiceFailure.Timeout), viewModel.error)
        assertNull(viewModel.fetched)

        viewModel.check()
        advanceUntilIdle()
        assertEquals(CheckResult.Failed(errorText(ServiceFailure.Network)), viewModel.checkResult)

        viewModel.openSettings()
        viewModel.nameDraft = "Work"
        viewModel.saveName()
        advanceUntilIdle()
        assertEquals(errorText(ServiceFailure.Network), viewModel.nameError)
        assertEquals("Work", viewModel.nameDraft)
    }

    @Test
    fun closedDialogsKeepNothing() = runTest {
        api.onFetchModels = { listOf("o3") }
        val viewModel = viewModel()

        viewModel.openSettings()
        viewModel.nameDraft = "Work"
        viewModel.closeSettings()
        viewModel.saveName()
        viewModel.fetchModels()
        advanceUntilIdle()
        viewModel.dismissFetched()

        assertFalse(viewModel.nameChanged)
        assertNull(viewModel.fetched)
        assertEquals(listOf(Call("fetchModels", "openai")), api.calls)
    }

    @Test
    fun theCheckModelFallsBackToTheFirstListedModel() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.pickedCheckModel = "o3"
        assertEquals("gpt-4o", viewModel.checkModel)

        viewModel.removeModel("gpt-4o")
        viewModel.removeModel("gpt-4o-mini")
        advanceUntilIdle()
        viewModel.check()
        advanceUntilIdle()

        assertNull(viewModel.checkModel)
        assertNull(viewModel.checkResult)
        assertFalse(api.calls.any { it.name.startsWith("check") })
    }

    @Test
    fun onlyTheLatestCheckReports() = runTest {
        val first = CompletableDeferred<String>()
        val second = CompletableDeferred<String>()
        api.onCheckProvider = { _, model ->
            if (model == "gpt-4o") first.await() else second.await()
        }
        val viewModel = viewModel()

        viewModel.check()
        advanceUntilIdle()
        viewModel.pickedCheckModel = "gpt-4o-mini"
        viewModel.check()
        advanceUntilIdle()
        first.complete("")
        advanceUntilIdle()
        assertEquals(CheckResult.Checking, viewModel.checkResult)

        second.complete("upstream 401")
        advanceUntilIdle()
        assertEquals(CheckResult.Failed(UiText.Raw("upstream 401")), viewModel.checkResult)
    }
}

private fun modelsPatchRequest(vararg ids: String) = updateProviderRequest {
    id = "openai"
    models = providerModelsPatch {
        models.addAll(ids.map { newModel(it, SAMPLE_MODEL_TEMPLATE) })
    }
}

private fun Provider.applied(req: UpdateProviderRequest): Provider = copy {
    if (req.hasName()) name = req.name
    if (req.hasBaseUrl()) baseUrl = req.baseUrl
    if (req.hasApiKey()) apiKey = req.apiKey
    if (req.hasApiPath()) apiPath = req.apiPath
    if (req.hasEnabled()) enabled = req.enabled
    if (req.hasModels()) {
        models.clear()
        models.addAll(req.models.modelsList)
    }
}
