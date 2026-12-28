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
import io.github.mistvesper.lemma.ui.components.SaveStatus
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

        viewModel.changeBaseUrl(" https://proxy.example.com/v1/ ")
        assertTrue(viewModel.dirty)
        viewModel.autoSave.commit()
        advanceUntilIdle()

        val expectedUrl = updateRequest(baseUrl = "https://proxy.example.com/v1/")
        assertEquals(listOf(Call("updateProvider", expectedUrl)), api.calls)
        assertEquals("https://proxy.example.com/v1/", viewModel.baseUrl)
        assertFalse(viewModel.dirty)
        assertEquals(listOf(viewModel.provider), changes)

        viewModel.apiKey = " sk-rotated "
        assertTrue(viewModel.dirty)
        viewModel.autoSave.commit()
        advanceUntilIdle()

        val expectedKey = updateRequest(apiKey = "sk-rotated")
        assertEquals(Call("updateProvider", expectedKey), api.calls.last())
        assertEquals("sk-rotated", viewModel.apiKey)
        assertFalse(viewModel.dirty)

        viewModel.apiKey = "  "
        assertTrue(viewModel.dirty)
        viewModel.autoSave.commit()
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

        viewModel.changeBaseUrl("api.example.com")
        viewModel.autoSave.commit()
        advanceUntilIdle()

        assertTrue(viewModel.dirty)
        assertEquals(failureText(failure), viewModel.baseUrlError)
        assertEquals(listOf(failure), viewModel.failures())
        assertEquals(1, api.calls.size)

        viewModel.changeBaseUrl("https://api.example.com")
        assertNull(viewModel.baseUrlError)
    }

    @Test
    fun aRefusedConnectionHoldsBackTheToggleThatFollowsIt() = runTest {
        api.onUpdateProvider = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()

        viewModel.changeBaseUrl("https://proxy.example.com/v1")
        viewModel.setEnabled(false)
        advanceUntilIdle()

        val expected = updateRequest(baseUrl = "https://proxy.example.com/v1")
        assertEquals(listOf(Call("updateProvider", expected)), api.calls)
        assertTrue(viewModel.provider.enabled)
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
    }

    @Test
    fun aToggleFollowsTheTypedConnection() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.apiKey = "sk-2"
        viewModel.setEnabled(false)
        advanceUntilIdle()

        assertEquals(
            listOf(
                Call("updateProvider", updateRequest(apiKey = "sk-2")),
                Call("updateProvider", updateRequest(enabled = false)),
            ),
            api.calls,
        )
        assertEquals("sk-2" to false, current.apiKey to current.enabled)
    }

    @Test
    fun whatIsTypedWhileASaveRunsStays() = runTest {
        val answer = CompletableDeferred<Provider>()
        api.onUpdateProvider = { answer.await() }
        val viewModel = viewModel()
        viewModel.apiKey = "sk-2"
        viewModel.autoSave.commit()
        advanceUntilIdle()

        viewModel.apiKey = "sk-23"
        answer.complete(stored.copy(apiKey = "sk-2"))
        advanceUntilIdle()

        assertEquals("sk-23", viewModel.apiKey)
        assertTrue(viewModel.autoSave.hasUnsaved)
    }

    @Test
    fun discardingRestoresStoredKeyAndConnectionFields() = runTest {
        val viewModel = viewModel()
        viewModel.apiKey = "sk-2"
        viewModel.apiPath = "/v2/chat"

        viewModel.autoSave.discard()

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
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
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
        viewModel.autoSave.commit()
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
    fun anAddedModelUsesTheTypedBaseUrlOnceItIsStored() = runTest {
        var current = stored
        api.onUpdateProvider = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.changeBaseUrl(" https://proxy.example.com/v1 ")
        viewModel.addModel("o3")
        advanceUntilIdle()

        assertEquals(
            Call("updateProvider", updateRequest(baseUrl = "https://proxy.example.com/v1")),
            api.calls.first(),
        )
        assertEquals(
            Call(
                "newModels",
                ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                "https://proxy.example.com/v1",
                listOf("o3"),
            ),
            api.calls[1],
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
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
    }

    @Test
    fun fetchingSavesTheTypedConnectionFirstAndRunsOnceAtATime() = runTest {
        val reply = CompletableDeferred<List<String>>()
        api.onFetchModels = { reply.await() }
        val viewModel = viewModel()

        viewModel.apiKey = " sk-2 "
        viewModel.fetchModels()
        viewModel.fetchModels()
        advanceUntilIdle()
        assertTrue(viewModel.fetching)
        reply.complete(listOf("gpt-4o", "o3"))
        advanceUntilIdle()

        assertFalse(viewModel.fetching)
        assertEquals(listOf("gpt-4o", "o3"), viewModel.fetched)
        assertEquals(
            listOf(
                Call("updateProvider", updateRequest(apiKey = "sk-2")),
                Call("fetchModels", "openai"),
            ),
            api.calls,
        )
    }

    @Test
    fun aRefusedConnectionStopsTheFetchTheAdditionAndTheCheck() = runTest {
        api.onUpdateProvider = { throw ServiceException(requestTimeoutFailure()) }
        val viewModel = viewModel()
        viewModel.apiKey = "sk-2"

        viewModel.fetchModels()
        viewModel.addModel("o3")
        viewModel.check()
        advanceUntilIdle()

        assertFalse(viewModel.fetching)
        assertNull(viewModel.checkResult)
        assertTrue(api.calls.all { it.name == "updateProvider" })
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
        api.onNewModels = { _, _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()

        viewModel.addModel("o3")
        advanceUntilIdle()
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)

        viewModel.addFetched(listOf("gpt-4o"))
        advanceUntilIdle()

        assertNull(viewModel.error)
        assertNull(viewModel.fetched)
        assertEquals(stored.models, viewModel.provider.models)
        assertEquals(listOf("newModels"), api.calls.map { it.name })
    }

    @Test
    fun theCheckSavesTheTypedConnectionFirst() = runTest {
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
        api.calls.clear()
        viewModel.check()
        assertEquals(CheckResult.Checking, viewModel.checkResult)
        advanceUntilIdle()

        assertEquals(
            listOf(
                Call("updateProvider", updateRequest(apiKey = "sk-wrong")),
                Call("checkProvider", "openai", "gpt-4o-mini"),
            ),
            api.calls,
        )
        assertEquals(CheckResult.Failed(failureNotice(rejected)), viewModel.checkResult)

        viewModel.apiKey = "sk-rotated"
        viewModel.autoSave.commit()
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
            listOf(notFoundFailure(FailureReason.ProviderNotFound)),
            viewModel.failures(),
        )

        api.onDeleteProvider = {}
        viewModel.delete()
        advanceUntilIdle()

        assertEquals(listOf("openai"), deletions)
    }

    @Test
    fun committingWaitsForAnEditAndSendsItOnce() = runTest {
        val viewModel = viewModel()

        viewModel.autoSave.commit()
        viewModel.apiPath = " /v2/chat "
        viewModel.autoSave.commit()
        viewModel.autoSave.commit()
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

        viewModel.changeBaseUrl("https://proxy.example.com/v1")
        viewModel.autoSave.commit()
        advanceUntilIdle()
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
        assertTrue(viewModel.dirty)

        viewModel.autoSave.discard()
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
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
        viewModel.closeSettings()
        advanceUntilIdle()
        assertEquals(SaveStatus.Idle, viewModel.autoSave.queue.status)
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
    fun switchingTheFormatSavesTypedEditsAndThenShowsItsStoredEndpoint() = runTest {
        val formats = listOf(ApiFormat.OPEN_AI_CHAT_COMPLETIONS, ApiFormat.ANTHROPIC_MESSAGES)
        val initial = stored.copy(formats = formats)
        val messages =
            initial.copy(
                apiFormat = ApiFormat.ANTHROPIC_MESSAGES,
                apiKey = "sk-typed",
                baseUrl = "https://api.example.com/anthropic",
                apiPath = "/messages",
                models = listOf(sampleModel("claude")),
            )
        api.onUpdateProvider = { req ->
            if (req.apiFormat == null) initial.applied(req) else messages
        }
        val viewModel = ProviderDetailViewModel(api, initial, {}, {})
        viewModel.apiKey = "sk-typed"

        viewModel.switchFormat(ApiFormat.ANTHROPIC_MESSAGES)
        advanceUntilIdle()

        val switch = updateRequest().copy(apiFormat = ApiFormat.ANTHROPIC_MESSAGES)
        assertEquals(
            listOf(
                Call("updateProvider", updateRequest(apiKey = "sk-typed")),
                Call("updateProvider", switch),
            ),
            api.calls,
        )
        assertEquals(messages, viewModel.provider)
        assertEquals(
            listOf("sk-typed", "https://api.example.com/anthropic", "/messages"),
            listOf(viewModel.apiKey, viewModel.baseUrl, viewModel.apiPath),
        )
        assertFalse(viewModel.dirty)
    }
}

/** Why the last saves failed. */
private fun ProviderDetailViewModel.failures() =
    (autoSave.queue.status as? SaveStatus.Failed)?.causes?.values.orEmpty().toList()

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
