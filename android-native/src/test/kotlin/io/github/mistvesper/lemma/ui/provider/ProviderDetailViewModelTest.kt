package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.notFoundFailure
import io.github.mistvesper.lemma.client.requestTimeoutFailure
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.unauthenticatedFailure
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.UpdateProviderRequest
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

    private fun viewModel() =
        ProviderDetailViewModel(api, stored, { changes += it }, { deletions += it })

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

        val expectedUrl = updateRequest(baseUrl = "https://proxy.example.com/v1/")
        assertEquals(listOf(Call("updateProvider", expectedUrl)), api.calls)
        assertEquals("https://proxy.example.com/v1/", viewModel.baseUrl)
        assertFalse(viewModel.dirty)
        assertEquals(listOf(viewModel.provider), changes)

        viewModel.apiKey = " sk-rotated "
        assertTrue(viewModel.dirty)
        viewModel.save()
        advanceUntilIdle()

        val expectedKey = updateRequest(apiKey = "sk-rotated")
        assertEquals(Call("updateProvider", expectedKey), api.calls.last())
        assertEquals("sk-rotated", viewModel.apiKey)
        assertFalse(viewModel.dirty)

        viewModel.apiKey = "  "
        assertTrue(viewModel.dirty)
        viewModel.save()
        advanceUntilIdle()

        val expectedClear = updateRequest(apiKey = "")
        assertEquals(Call("updateProvider", expectedClear), api.calls.last())
        assertEquals("", viewModel.apiKey)
        assertFalse(viewModel.dirty)
    }

    @Test
    fun aViolationOfTheBaseUrlShowsUnderTheBaseUrlField() = runTest {
        val failure =
            fieldFailure(
                listOf(
                    violation(
                        Field.ProviderBaseUrl,
                        FieldRule.MALFORMED,
                    )
                )
            )
        api.onUpdateProvider = { throw ServiceException(failure) }
        val viewModel = viewModel()

        viewModel.baseUrl = "api.example.com"
        viewModel.save()
        advanceUntilIdle()

        assertTrue(viewModel.dirty)
        assertEquals(failureText(failure), viewModel.baseUrlError)
        assertNull(viewModel.error)
        assertEquals(1, api.calls.size)
    }

    @Test
    fun aLaterActionClearsTheInlineViolation() = runTest {
        val failure =
            fieldFailure(
                listOf(
                    violation(
                        Field.ProviderBaseUrl,
                        FieldRule.MALFORMED,
                    )
                )
            )
        var failing = true
        api.onUpdateProvider = { req ->
            if (failing) throw ServiceException(failure) else stored.applied(req)
        }
        val viewModel = viewModel()
        viewModel.baseUrl = "api.example.com"
        viewModel.save()
        advanceUntilIdle()
        assertEquals(failureText(failure), viewModel.baseUrlError)

        failing = false
        viewModel.setEnabled(false)
        advanceUntilIdle()

        assertNull(viewModel.baseUrlError)
        assertNull(viewModel.error)
        assertFalse(viewModel.provider.enabled)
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
            throw ServiceException(engineDisconnectedFailure())
        }
        val viewModel = viewModel()

        viewModel.setEnabled(false)
        advanceUntilIdle()
        assertFalse(viewModel.provider.enabled)
        gate.complete(Unit)
        advanceUntilIdle()

        assertTrue(viewModel.provider.enabled)
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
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
            if (req.enabled != null) {
                toggleGate.await()
                throw ServiceException(engineDisconnectedFailure())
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
    fun anAddedModelComesFromTheEngineAndGoesFirst() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val created = sampleModel("o3", tools = false).copy(contextWindow = 4_096)
        api.onNewModels = { _, _, ids -> ids.map { created } }
        val viewModel = viewModel()

        viewModel.addModel(" o3 ")
        viewModel.addModel("gpt-4o")
        viewModel.addModel(" ")
        advanceUntilIdle()

        assertEquals(
            listOf(
                Call(
                    "newModels",
                    ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                    "https://api.example.com/v1",
                    listOf("o3"),
                ),
                Call(
                    "updateProvider",
                    modelsPatchRequest(
                        created,
                        sampleModel("gpt-4o"),
                        sampleModel("gpt-4o-mini"),
                    ),
                ),
            ),
            api.calls,
        )
        assertEquals(
            listOf(created, sampleModel("gpt-4o"), sampleModel("gpt-4o-mini")),
            viewModel.provider.models,
        )
    }

    @Test
    fun aModelAddedTwiceAtOnceIsSavedOnce() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.addModel("o3")
        viewModel.addModel("o3")
        advanceUntilIdle()

        assertEquals(
            listOf(
                Call(
                    "newModels",
                    ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                    "https://api.example.com/v1",
                    listOf("o3"),
                ),
                Call(
                    "newModels",
                    ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                    "https://api.example.com/v1",
                    listOf("o3"),
                ),
                Call(
                    "updateProvider",
                    modelsPatchRequest(
                        sampleModel("o3"),
                        sampleModel("gpt-4o"),
                        sampleModel("gpt-4o-mini"),
                    ),
                ),
            ),
            api.calls,
        )
        assertEquals(
            listOf("o3", "gpt-4o", "gpt-4o-mini"),
            viewModel.provider.models.map { it.id },
        )
    }

    @Test
    fun anAddedModelUsesTheDraftBaseUrl() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.baseUrl = " https://proxy.example.com/v1 "
        viewModel.addModel("o3")
        advanceUntilIdle()

        assertEquals(
            Call(
                "newModels",
                ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                "https://proxy.example.com/v1",
                listOf("o3"),
            ),
            api.calls.first(),
        )
    }

    @Test
    fun aFailureWhileAnotherAddIsPendingSurvivesTheSuccessfulAdd() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val gate = CompletableDeferred<Unit>()
        api.onNewModels = { _, _, ids ->
            if (ids == listOf("o3")) throw ServiceException(engineDisconnectedFailure())
            gate.await()
            ids.map { sampleModel(it) }
        }
        val viewModel = viewModel()

        viewModel.addModel("o3")
        viewModel.addModel("o4")
        advanceUntilIdle()

        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
        assertEquals(stored.models, viewModel.provider.models)

        gate.complete(Unit)
        advanceUntilIdle()

        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
        assertEquals(
            listOf("o4", "gpt-4o", "gpt-4o-mini"),
            viewModel.provider.models.map { it.id },
        )
    }

    @Test
    fun aFailedNewModelsShowsTheNoticeAndSavesNothing() = runTest {
        api.onNewModels = { _, _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()

        viewModel.addModel("o3")
        viewModel.addFetched(listOf("o4"))
        advanceUntilIdle()

        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
        assertEquals(stored.models, viewModel.provider.models)
        assertEquals(emptyList(), changes)
        assertEquals(2, api.calls.size)
        assertTrue(api.calls.all { it.name == "newModels" })
    }

    @Test
    fun toolCallingTogglePreservesExistingModelParams() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.setToolCalling("gpt-4o", false)
        advanceUntilIdle()

        val expected = listOf(sampleModel("gpt-4o", tools = false), sampleModel("gpt-4o-mini"))
        assertEquals(expected, viewModel.provider.models)
        assertEquals(
            listOf(
                Call(
                    "updateProvider",
                    updateRequest(models = expected),
                )
            ),
            api.calls,
        )
    }

    @Test
    fun aRejectedToolCallingChangeRestoresTheModels() = runTest {
        api.onUpdateProvider = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()

        viewModel.setToolCalling("gpt-4o", false)
        advanceUntilIdle()

        assertTrue(viewModel.provider.models.all { it.capabilities.tools })
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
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
            viewModel.provider.models.map { it.id },
        )
        assertEquals(
            listOf(
                Call(
                    "newModels",
                    ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                    "https://api.example.com/v1",
                    listOf("o3"),
                ),
                Call(
                    "updateProvider",
                    modelsPatchRequest(
                        sampleModel("gpt-4o"),
                        sampleModel("gpt-4o-mini"),
                        sampleModel("o3"),
                    ),
                ),
            ),
            api.calls,
        )
    }

    @Test
    fun pickedFetchedModelsKeepTheOrderTheyWerePickedIn() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.addFetched(listOf("o3", "o4"))
        advanceUntilIdle()

        assertEquals(
            listOf("gpt-4o", "gpt-4o-mini", "o3", "o4"),
            viewModel.provider.models.map { it.id },
        )
        assertEquals(
            listOf(
                Call(
                    "newModels",
                    ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                    "https://api.example.com/v1",
                    listOf("o3", "o4"),
                ),
                Call(
                    "updateProvider",
                    modelsPatchRequest(
                        sampleModel("gpt-4o"),
                        sampleModel("gpt-4o-mini"),
                        sampleModel("o3"),
                        sampleModel("o4"),
                    ),
                ),
            ),
            api.calls,
        )
    }

    @Test
    fun pickingOnlyListedModelsClearsTheNoticeAndAddsNothing() = runTest {
        api.onUpdateProvider = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()

        viewModel.setEnabled(false)
        advanceUntilIdle()
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)

        viewModel.addFetched(listOf("gpt-4o"))
        advanceUntilIdle()

        assertNull(viewModel.error)
        assertNull(viewModel.fetched)
        assertEquals(stored.models, viewModel.provider.models)
        assertEquals(
            listOf(
                Call(
                    "updateProvider",
                    updateRequest(enabled = false),
                )
            ),
            api.calls,
        )
    }

    @Test
    fun theCheckUsesTheStoredProviderAndIsGatedWhileDirty() = runTest {
        val rejected = unauthenticatedFailure(FailureReason.ApiKeyInvalid)
        api.onCheckProvider = { _, model ->
            if (model != "gpt-4o") throw ServiceException(rejected)
        }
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
        assertEquals(CheckResult.Failed(failureNotice(rejected)), viewModel.checkResult)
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
        api.onDeleteProvider = {
            throw ServiceException(notFoundFailure(FailureReason.ProviderNotFound))
        }
        val viewModel = viewModel()

        viewModel.delete()
        advanceUntilIdle()
        assertEquals(emptyList(), deletions)
        assertEquals(
            failureNotice(notFoundFailure(FailureReason.ProviderNotFound)),
            viewModel.error,
        )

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

        val expected = updateRequest(apiPath = "/v2/chat")
        assertEquals(listOf(Call("updateProvider", expected)), api.calls)
    }

    @Test
    fun failedRequestsShowTheirReason() = runTest {
        api.onUpdateProvider = { throw ServiceException(engineDisconnectedFailure()) }
        api.onFetchModels = { throw ServiceException(requestTimeoutFailure()) }
        api.onCheckProvider = { _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()

        viewModel.baseUrl = "https://proxy.example.com/v1"
        viewModel.save()
        advanceUntilIdle()
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
        assertTrue(viewModel.dirty)

        viewModel.discardEdits()
        viewModel.fetchModels()
        advanceUntilIdle()
        assertEquals(failureNotice(requestTimeoutFailure()), viewModel.error)
        assertNull(viewModel.fetched)

        viewModel.check()
        advanceUntilIdle()
        assertEquals(
            CheckResult.Failed(failureNotice(engineDisconnectedFailure())),
            viewModel.checkResult,
        )

        viewModel.openSettings()
        viewModel.nameDraft = "Work"
        viewModel.saveName()
        advanceUntilIdle()
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.nameError)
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
        val rejected = unauthenticatedFailure(FailureReason.ApiKeyInvalid)
        val first = CompletableDeferred<Unit>()
        val second = CompletableDeferred<Unit>()
        api.onCheckProvider = { _, model ->
            if (model == "gpt-4o") {
                first.await()
                throw ServiceException(rejected)
            }
            second.await()
            throw ServiceException(rejected)
        }
        val viewModel = viewModel()

        viewModel.check()
        advanceUntilIdle()
        viewModel.pickedCheckModel = "gpt-4o-mini"
        viewModel.check()
        advanceUntilIdle()
        first.complete(Unit)
        advanceUntilIdle()
        assertEquals(CheckResult.Checking, viewModel.checkResult)

        second.complete(Unit)
        advanceUntilIdle()
        assertEquals(CheckResult.Failed(failureNotice(rejected)), viewModel.checkResult)
    }

    @Test
    fun switchingTheFormatReplacesUnsavedConnectionEditsWithItsStoredEndpoint() = runTest {
        val formats = listOf(ApiFormat.OPEN_AI_CHAT_COMPLETIONS, ApiFormat.ANTHROPIC_MESSAGES)
        val messages =
            stored.copy(
                formats = formats,
                apiFormat = ApiFormat.ANTHROPIC_MESSAGES,
                baseUrl = "https://api.example.com/anthropic",
                apiPath = "/messages",
                models = listOf(sampleModel("claude")),
            )
        api.onUpdateProvider = { messages }
        val viewModel = ProviderDetailViewModel(api, stored.copy(formats = formats), {}, {})
        viewModel.apiKey = "sk-draft"
        viewModel.baseUrl = "https://draft.example.com"
        viewModel.apiPath = "/draft"

        viewModel.switchFormat(ApiFormat.ANTHROPIC_MESSAGES)
        advanceUntilIdle()

        val expected = updateRequest().copy(apiFormat = ApiFormat.ANTHROPIC_MESSAGES)
        assertEquals(listOf(Call("updateProvider", expected)), api.calls)
        assertEquals(messages, viewModel.provider)
        assertEquals(
            listOf("sk-test", "https://api.example.com/anthropic", "/messages"),
            listOf(viewModel.apiKey, viewModel.baseUrl, viewModel.apiPath),
        )
        assertFalse(viewModel.dirty)
    }
}

private fun updateRequest(
    baseUrl: String? = null,
    apiKey: String? = null,
    enabled: Boolean? = null,
    apiPath: String? = null,
    models: List<Model>? = null,
): UpdateProviderRequest =
    UpdateProviderRequest(
        id = "openai",
        apiFormat = null,
        name = null,
        baseUrl = baseUrl,
        apiKey = apiKey,
        enabled = enabled,
        apiPath = apiPath,
        modelsPath = null,
        models = models,
    )

private fun modelsPatchRequest(vararg added: Model): UpdateProviderRequest =
    updateRequest(models = added.toList())

private fun Provider.applied(req: UpdateProviderRequest): Provider =
    copy(
        name = req.name ?: name,
        baseUrl = req.baseUrl ?: baseUrl,
        apiKey = req.apiKey ?: apiKey,
        enabled = req.enabled ?: enabled,
        apiPath = req.apiPath ?: apiPath,
        models = req.models ?: models,
    )
