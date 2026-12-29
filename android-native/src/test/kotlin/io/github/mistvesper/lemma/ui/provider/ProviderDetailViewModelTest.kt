package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.OPENAI_ENDPOINT
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.applied
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.notFoundFailure
import io.github.mistvesper.lemma.client.requestTimeoutFailure
import io.github.mistvesper.lemma.client.sampleEndpoint
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.unauthenticatedFailure
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.client.withEndpoints
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.UpdateProviderEndpointRequest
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
    private val api =
        FakeLemmaApi().apply { onUpdateProviderEndpoint = { req -> stored.applied(req) } }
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
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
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
        assertEquals(listOf(Call("updateProviderEndpoint", expectedUrl)), api.calls)
        assertEquals("https://proxy.example.com/v1/", viewModel.baseUrl)
        assertFalse(viewModel.dirty)
        assertEquals(listOf(viewModel.provider), changes)

        viewModel.apiKey = " sk-rotated "
        assertTrue(viewModel.dirty)
        viewModel.autoSave.commit()
        advanceUntilIdle()

        val expectedKey = updateRequest(apiKey = "sk-rotated")
        assertEquals(Call("updateProviderEndpoint", expectedKey), api.calls.last())
        assertEquals("sk-rotated", viewModel.apiKey)
        assertFalse(viewModel.dirty)

        viewModel.apiKey = "  "
        assertTrue(viewModel.dirty)
        viewModel.autoSave.commit()
        advanceUntilIdle()

        val expectedClear = updateRequest(apiKey = "")
        assertEquals(Call("updateProviderEndpoint", expectedClear), api.calls.last())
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
        api.onUpdateProviderEndpoint = { throw ServiceException(failure) }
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
        api.onUpdateProviderEndpoint = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()

        viewModel.changeBaseUrl("https://proxy.example.com/v1")
        viewModel.setEnabled(false)
        advanceUntilIdle()

        val expected = updateRequest(baseUrl = "https://proxy.example.com/v1")
        assertEquals(listOf(Call("updateProviderEndpoint", expected)), api.calls)
        assertTrue(viewModel.endpoint.enabled)
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
    }

    @Test
    fun aToggleFollowsTheTypedConnection() = runTest {
        var current = stored
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.apiKey = "sk-2"
        viewModel.setEnabled(false)
        advanceUntilIdle()

        assertEquals(
            listOf(
                Call("updateProviderEndpoint", updateRequest(apiKey = "sk-2")),
                Call("updateProviderEndpoint", updateRequest(enabled = false)),
            ),
            api.calls,
        )
        assertEquals("sk-2" to false, current.endpoints.single().let { it.apiKey to it.enabled })
    }

    @Test
    fun whatIsTypedWhileASaveRunsStays() = runTest {
        val answer = CompletableDeferred<Provider>()
        api.onUpdateProviderEndpoint = { answer.await() }
        val viewModel = viewModel()
        viewModel.apiKey = "sk-2"
        viewModel.autoSave.commit()
        advanceUntilIdle()

        viewModel.apiKey = "sk-23"
        answer.complete(stored.withEndpoints { copy(apiKey = "sk-2") })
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
        api.onUpdateProviderEndpoint = {
            gate.await()
            throw ServiceException(engineDisconnectedFailure())
        }
        val viewModel = viewModel()

        viewModel.setEnabled(false)
        advanceUntilIdle()
        assertFalse(viewModel.endpoint.enabled)
        gate.complete(Unit)
        advanceUntilIdle()

        assertTrue(viewModel.endpoint.enabled)
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
        assertEquals(listOf(false, true), changes.map { it.endpoints.single().enabled })

        api.onUpdateProviderEndpoint = { req -> stored.applied(req) }
        viewModel.setEnabled(false)
        advanceUntilIdle()
        assertFalse(viewModel.endpoint.enabled)
    }

    @Test
    fun aRejectedToggleKeepsTheKeySavedWhileItRan() = runTest {
        val toggleGate = CompletableDeferred<Unit>()
        var current = stored
        api.onUpdateProviderEndpoint = { req ->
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

        assertEquals("sk-new" to true, viewModel.endpoint.apiKey to viewModel.endpoint.enabled)
    }

    @Test
    fun anAddedModelComesFromTheEngineAndGoesFirst() = runTest {
        var current = stored
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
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
                    "updateProviderEndpoint",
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
            viewModel.endpoint.models,
        )
    }

    @Test
    fun aModelAddedTwiceAtOnceIsSavedOnce() = runTest {
        var current = stored
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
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
                    "updateProviderEndpoint",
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
            viewModel.endpoint.models.map { it.id },
        )
    }

    @Test
    fun anAddedModelUsesTheTypedBaseUrlOnceItIsStored() = runTest {
        var current = stored
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.changeBaseUrl(" https://proxy.example.com/v1 ")
        viewModel.addModel("o3")
        advanceUntilIdle()

        assertEquals(
            Call("updateProviderEndpoint", updateRequest(baseUrl = "https://proxy.example.com/v1")),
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
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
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
        assertEquals(stored.endpoints.single().models, viewModel.endpoint.models)

        gate.complete(Unit)
        advanceUntilIdle()

        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
        assertEquals(
            listOf("o4", "gpt-4o", "gpt-4o-mini"),
            viewModel.endpoint.models.map { it.id },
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
        assertEquals(stored.endpoints.single().models, viewModel.endpoint.models)
        assertEquals(emptyList(), changes)
        assertEquals(2, api.calls.size)
        assertTrue(api.calls.all { it.name == "newModels" })
    }

    @Test
    fun toolCallingTogglePreservesExistingModelParams() = runTest {
        var current = stored
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.setToolCalling("gpt-4o", false)
        advanceUntilIdle()

        val expected = listOf(sampleModel("gpt-4o", tools = false), sampleModel("gpt-4o-mini"))
        assertEquals(expected, viewModel.endpoint.models)
        assertEquals(
            listOf(
                Call(
                    "updateProviderEndpoint",
                    updateRequest(models = expected),
                )
            ),
            api.calls,
        )
    }

    @Test
    fun aRejectedToolCallingChangeRestoresTheModels() = runTest {
        api.onUpdateProviderEndpoint = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()

        viewModel.setToolCalling("gpt-4o", false)
        advanceUntilIdle()

        assertTrue(viewModel.endpoint.models.all { it.capabilities.tools })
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
                Call("updateProviderEndpoint", updateRequest(apiKey = "sk-2")),
                Call("fetchModels", OPENAI_ENDPOINT),
            ),
            api.calls,
        )
    }

    @Test
    fun aRefusedConnectionStopsTheFetchTheAdditionAndTheCheck() = runTest {
        api.onUpdateProviderEndpoint = { throw ServiceException(requestTimeoutFailure()) }
        val viewModel = viewModel()
        viewModel.apiKey = "sk-2"

        viewModel.fetchModels()
        viewModel.addModel("o3")
        viewModel.check()
        advanceUntilIdle()

        assertFalse(viewModel.fetching)
        assertNull(viewModel.checkResult)
        assertTrue(api.calls.all { it.name == "updateProviderEndpoint" })
    }

    @Test
    fun pickedFetchedModelsAreAppendedWithoutDuplicates() = runTest {
        var current = stored
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.addFetched(listOf("gpt-4o", "o3"))
        advanceUntilIdle()

        assertNull(viewModel.fetched)
        assertEquals(
            listOf("gpt-4o", "gpt-4o-mini", "o3"),
            viewModel.endpoint.models.map { it.id },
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
                    "updateProviderEndpoint",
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
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.addFetched(listOf("o3", "o4"))
        advanceUntilIdle()

        assertEquals(
            listOf("gpt-4o", "gpt-4o-mini", "o3", "o4"),
            viewModel.endpoint.models.map { it.id },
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
                    "updateProviderEndpoint",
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
        assertEquals(stored.endpoints.single().models, viewModel.endpoint.models)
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
                Call("updateProviderEndpoint", updateRequest(apiKey = "sk-wrong")),
                Call("checkProvider", OPENAI_ENDPOINT, "gpt-4o-mini"),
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
        api.onUpdateProvider = { req -> stored.copy(name = req.name) }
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
        assertEquals(
            listOf("Work", "openai").map {
                Call("updateProvider", UpdateProviderRequest("openai", it))
            },
            api.calls,
        )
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
        assertEquals(listOf(Call("updateProviderEndpoint", expected)), api.calls)
    }

    @Test
    fun failedRequestsShowTheirReason() = runTest {
        api.onUpdateProvider = { throw ServiceException(engineDisconnectedFailure()) }
        api.onUpdateProviderEndpoint = { throw ServiceException(engineDisconnectedFailure()) }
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
        assertEquals(listOf(Call("fetchModels", OPENAI_ENDPOINT)), api.calls)
    }

    @Test
    fun theCheckModelFallsBackToTheFirstListedModel() = runTest {
        var current = stored
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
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

    private val messages =
        sampleEndpoint(
                "openai",
                "claude",
                apiFormat = ApiFormat.ANTHROPIC_MESSAGES,
                enabled = false,
                apiKey = "sk-messages",
            )
            .copy(baseUrl = "https://api.example.com/anthropic", apiPath = "/messages")
    private val relay = stored.copy(endpoints = stored.endpoints + messages)

    @Test
    fun typedEditsAreSavedOnTheirEndpointBeforeAnotherOneOpens() = runTest {
        api.onUpdateProviderEndpoint = { req -> relay.applied(req) }
        val viewModel = ProviderDetailViewModel(api, relay, {}, {})
        viewModel.apiKey = "sk-typed"

        viewModel.openEndpoint(ApiFormat.ANTHROPIC_MESSAGES)
        advanceUntilIdle()

        assertEquals(
            listOf(Call("updateProviderEndpoint", updateRequest(apiKey = "sk-typed"))),
            api.calls,
        )
        assertEquals("sk-typed", viewModel.provider.endpoints.first().apiKey)
        assertEquals(messages, viewModel.endpoint)
        assertEquals(
            listOf("sk-messages", "https://api.example.com/anthropic", "/messages"),
            listOf(viewModel.apiKey, viewModel.baseUrl, viewModel.apiPath),
        )
        assertFalse(viewModel.dirty)
    }

    @Test
    fun modelsRequestedForAnEndpointStayOnItWhenAnotherOneOpensMeanwhile() = runTest {
        var current = relay
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        val built = CompletableDeferred<List<Model>>()
        val fetched = CompletableDeferred<List<String>>()
        api.onNewModels = { _, _, _ -> built.await() }
        api.onFetchModels = { fetched.await() }
        val viewModel = ProviderDetailViewModel(api, relay, {}, {})

        viewModel.addModel("o3")
        viewModel.fetchModels()
        advanceUntilIdle()
        viewModel.openEndpoint(ApiFormat.ANTHROPIC_MESSAGES)
        built.complete(listOf(sampleModel("o3")))
        fetched.complete(listOf("o4"))
        advanceUntilIdle()

        assertEquals(
            listOf(listOf("o3", "gpt-4o", "gpt-4o-mini"), listOf("claude")),
            current.endpoints.map { endpoint -> endpoint.models.map { it.id } },
        )
        assertNull(viewModel.fetched)
        assertFalse(viewModel.fetching)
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
): UpdateProviderEndpointRequest =
    UpdateProviderEndpointRequest(
        endpointId = OPENAI_ENDPOINT,
        baseUrl = baseUrl,
        apiKey = apiKey,
        enabled = enabled,
        apiPath = apiPath,
        models = models,
    )

private fun modelsPatchRequest(vararg added: Model): UpdateProviderEndpointRequest =
    updateRequest(models = added.toList())
