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
import io.github.mistvesper.lemma.client.samplePredefinedProvider
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.unauthenticatedFailure
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.client.withEndpoints
import io.github.mistvesper.lemma.core.AddProviderEndpointRequest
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
import kotlinx.coroutines.completeWith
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

    private fun viewModel(provider: Provider = stored, endpointId: String = OPENAI_ENDPOINT) =
        ProviderDetailViewModel(
            api,
            provider,
            endpointId,
            { changes += it },
            { deletions += it },
        )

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

        assertEquals(listOf(failureNotice(engineDisconnectedFailure())), viewModel.errors)
        assertEquals(stored.endpoints.single().models, viewModel.endpoint.models)

        gate.complete(Unit)
        advanceUntilIdle()

        assertEquals(listOf(failureNotice(engineDisconnectedFailure())), viewModel.errors)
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

        assertEquals(listOf(failureNotice(engineDisconnectedFailure())), viewModel.errors)
        assertEquals(stored.endpoints.single().models, viewModel.endpoint.models)
        assertEquals(emptyList(), changes)
        assertEquals(2, api.calls.size)
        assertTrue(api.calls.all { it.name == "newModels" })
    }

    @Test
    fun disablingAModelKeepsItsOtherSettings() = runTest {
        var current = stored
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()

        viewModel.setModelEnabled("gpt-4o", false)
        advanceUntilIdle()

        val expected =
            listOf(sampleModel("gpt-4o").copy(enabled = false), sampleModel("gpt-4o-mini"))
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
    fun aRejectedModelToggleRestoresTheModels() = runTest {
        api.onUpdateProviderEndpoint = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()

        viewModel.setModelEnabled("gpt-4o", false)
        advanceUntilIdle()

        assertTrue(viewModel.endpoint.models.all { it.enabled })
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
        assertEquals(ModelFetchState.Fetching, viewModel.fetchState)
        reply.complete(listOf("gpt-4o", "o3"))
        advanceUntilIdle()

        assertEquals(ModelFetchState.Picking(listOf("gpt-4o", "o3")), viewModel.fetchState)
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

        assertEquals(ModelFetchState.Idle, viewModel.fetchState)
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

        assertEquals(ModelFetchState.Idle, viewModel.fetchState)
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
        assertEquals(listOf(failureNotice(engineDisconnectedFailure())), viewModel.errors)

        viewModel.addFetched(listOf("gpt-4o"))
        advanceUntilIdle()

        assertEquals(emptyList(), viewModel.errors)
        assertEquals(ModelFetchState.Idle, viewModel.fetchState)
        assertEquals(stored.endpoints.single().models, viewModel.endpoint.models)
        assertEquals(listOf("newModels"), api.calls.map { it.name })
    }

    @Test
    fun fetchingAndAddingModelsKeepEachOthersOutcome() = runTest {
        api.onNewModels = { _, _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        api.onFetchModels = { listOf("o3") }
        val viewModel = viewModel()
        val addFailure = failureNotice(engineDisconnectedFailure())
        val fetchFailure = failureNotice(requestTimeoutFailure())

        viewModel.fetchModels()
        viewModel.addModel("o4")
        advanceUntilIdle()
        assertEquals(ModelFetchState.Picking(listOf("o3")), viewModel.fetchState)
        assertEquals(listOf(addFailure), viewModel.errors)

        api.onFetchModels = { throw ServiceException(requestTimeoutFailure()) }
        viewModel.fetchModels()
        advanceUntilIdle()
        assertEquals(listOf(addFailure, fetchFailure), viewModel.errors)

        viewModel.addModel("o4")
        assertEquals(ModelFetchState.Failed(fetchFailure), viewModel.fetchState)
        assertEquals(listOf(fetchFailure), viewModel.errors)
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

        viewModel.rename.open()
        assertFalse(viewModel.rename.changed)
        viewModel.rename.change("Work")
        viewModel.rename.save()
        advanceUntilIdle()
        viewModel.rename.open()
        viewModel.rename.change("  ")
        assertTrue(viewModel.rename.changed)
        viewModel.rename.save()
        advanceUntilIdle()

        assertNull(viewModel.rename.draft)
        assertEquals(listOf("Work", "openai"), changes.map { it.name })
        assertEquals(
            listOf("Work", "openai").map {
                Call("updateProvider", UpdateProviderRequest("openai", it))
            },
            api.calls,
        )
    }

    @Test
    fun aRenameThatEndsAfterItsDialogClosedLeavesTheNextDialogAsItIs() = runTest {
        val outcomes =
            listOf(
                Result.success(stored.copy(name = "First")),
                Result.failure(ServiceException(engineDisconnectedFailure())),
            )
        for (outcome in outcomes) {
            val answer = CompletableDeferred<Provider>()
            api.onUpdateProvider = { answer.await() }
            val viewModel = viewModel()
            viewModel.rename.open()
            viewModel.rename.change("First")
            viewModel.rename.save()
            advanceUntilIdle()
            viewModel.rename.change("Ignored")
            assertTrue(viewModel.rename.saving)
            assertEquals("First", viewModel.rename.draft)

            viewModel.rename.close()
            viewModel.rename.open()
            viewModel.rename.change("Second")
            val reopened = viewModel.rename.state
            answer.completeWith(outcome)
            advanceUntilIdle()

            assertEquals(reopened, viewModel.rename.state)
            assertEquals(outcome.getOrDefault(stored).name, viewModel.provider.name)
            assertEquals(emptyList(), viewModel.failures())
        }
    }

    @Test
    fun aReopenedRenameKeepsSavingWhileTheFirstOneFails() = runTest {
        val first = CompletableDeferred<Provider>()
        val second = CompletableDeferred<Provider>()
        api.onUpdateProvider = { if (it.name == "First") first.await() else second.await() }
        val viewModel = viewModel()
        viewModel.rename.open()
        viewModel.rename.change("First")
        viewModel.rename.save()
        advanceUntilIdle()
        viewModel.rename.close()
        viewModel.rename.open()
        viewModel.rename.change("Second")
        viewModel.rename.save()

        first.completeExceptionally(ServiceException(engineDisconnectedFailure()))
        advanceUntilIdle()
        assertTrue(viewModel.rename.saving)
        assertNull(viewModel.rename.error)

        second.complete(stored.copy(name = "Second"))
        advanceUntilIdle()
        assertEquals(ProviderRenameState.Closed, viewModel.rename.state)
        assertEquals("Second", viewModel.provider.name)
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
        assertEquals(listOf(failureNotice(requestTimeoutFailure())), viewModel.errors)

        viewModel.check()
        advanceUntilIdle()
        assertEquals(
            CheckResult.Failed(failureNotice(engineDisconnectedFailure())),
            viewModel.checkResult,
        )

        viewModel.rename.open()
        viewModel.rename.change("Work")
        viewModel.rename.save()
        advanceUntilIdle()
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.rename.error)
        assertEquals("Work", viewModel.rename.draft)
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
        viewModel.rename.close()
        advanceUntilIdle()
        assertEquals(SaveStatus.Idle, viewModel.autoSave.queue.status)
    }

    @Test
    fun closedDialogsKeepNothing() = runTest {
        api.onFetchModels = { listOf("o3") }
        val viewModel = viewModel()

        viewModel.rename.open()
        viewModel.rename.change("Work")
        viewModel.rename.close()
        viewModel.rename.save()
        viewModel.fetchModels()
        advanceUntilIdle()
        viewModel.dismissFetched()

        assertFalse(viewModel.rename.changed)
        assertEquals(ModelFetchState.Idle, viewModel.fetchState)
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

    @Test
    fun aBlankNameLetsTheEngineRestoreThePresetNameOfABuiltInProvider() = runTest {
        val renamed = builtin().copy(name = "Work", resettable = true)
        api.onUpdateProvider = { builtin() }
        val viewModel = viewModel(renamed)

        viewModel.rename.open()
        viewModel.rename.change(" ")
        assertTrue(viewModel.rename.changed)
        viewModel.rename.save()
        advanceUntilIdle()

        assertEquals(
            listOf(Call("updateProvider", UpdateProviderRequest("openai", ""))),
            api.calls,
        )
        assertEquals("openai", viewModel.provider.name)
    }

    @Test
    fun aBuiltInEndpointIsEnabledOnlyWithAKeyWhichIsSavedFirst() = runTest {
        var current = builtin()
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel(current)
        assertFalse(viewModel.canEnable)
        viewModel.setEnabled(true)
        advanceUntilIdle()
        assertEquals(emptyList(), api.calls)

        viewModel.apiKey = " sk-draft "
        assertTrue(viewModel.canEnable)
        viewModel.setEnabled(true)
        advanceUntilIdle()

        assertEquals(
            listOf(updateRequest(apiKey = "sk-draft"), updateRequest(enabled = true)).map {
                Call("updateProviderEndpoint", it)
            },
            api.calls,
        )
        assertEquals("sk-draft" to true, viewModel.endpoint.apiKey to viewModel.endpoint.enabled)
    }

    @Test
    fun aCustomEndpointNeedsNoKeyToBeEnabled() = runTest {
        val viewModel = viewModel(stored.withEndpoints { copy(apiKey = "", enabled = false) })

        assertTrue(viewModel.canEnable)
        viewModel.setEnabled(true)
        advanceUntilIdle()

        assertEquals(
            listOf(Call("updateProviderEndpoint", updateRequest(enabled = true))),
            api.calls,
        )
    }

    @Test
    fun onlyTheOpenEndpointIsShownAndChanged() = runTest {
        var current = relay
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel(relay, messages.id)
        assertEquals(
            listOf("sk-messages", "https://api.example.com/anthropic", "/messages"),
            listOf(viewModel.apiKey, viewModel.baseUrl, viewModel.apiPath),
        )

        viewModel.apiKey = "sk-2"
        viewModel.addModel("claude-2")
        viewModel.fetchModels()
        viewModel.check()
        advanceUntilIdle()

        assertEquals(stored.endpoints.single(), viewModel.provider.endpoints.first())
        assertEquals("sk-2", viewModel.endpoint.apiKey)
        assertEquals(listOf("claude-2", "claude"), viewModel.endpoint.models.map { it.id })
        assertTrue(Call("fetchModels", messages.id) in api.calls)
        assertTrue(api.calls.any { it.name == "checkProvider" && it.args.first() == messages.id })
    }

    @Test
    fun formatsAreOfferedOnceTheTypedConnectionIsStored() = runTest {
        var current = stored
        api.onUpdateProviderEndpoint = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()
        viewModel.changeBaseUrl("https://proxy.example.com/v1")

        viewModel.offerFormats()
        advanceUntilIdle()
        assertEquals(FormatAdditionState.Closed, viewModel.formats.state)
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())

        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        api.onAddProviderEndpoint = { current.copy(endpoints = current.endpoints + messages) }
        viewModel.offerFormats()
        advanceUntilIdle()
        repeat(2) { viewModel.formats.add(ApiFormat.ANTHROPIC_MESSAGES) }
        advanceUntilIdle()

        val request =
            AddProviderEndpointRequest(
                "openai",
                ApiFormat.ANTHROPIC_MESSAGES,
                "https://proxy.example.com/v1",
            )
        assertEquals(
            listOf(Call("addProviderEndpoint", request)),
            api.calls.filter { it.name == "addProviderEndpoint" },
        )
        assertEquals(FormatAdditionState.Added(messages.id), viewModel.formats.state)
        viewModel.formats.finish()
        assertEquals(FormatAdditionState.Closed, viewModel.formats.state)
        assertEquals(viewModel.provider, changes.last())
        assertEquals(2, viewModel.provider.endpoints.size)
    }

    @Test
    fun resettingGivesUpTheDraftsAndShowsThePresetSettings() = runTest {
        val preset = builtin()
        api.onResetProvider = { preset }
        val viewModel =
            viewModel(preset.copy(resettable = true).withEndpoints { copy(apiKey = "sk-saved") })
        viewModel.changeBaseUrl("not stored")

        viewModel.reset()
        advanceUntilIdle()

        assertEquals(listOf(Call("resetProvider", "openai")), api.calls)
        assertEquals(preset, viewModel.provider)
        assertEquals(
            listOf("", preset.endpoints.single().baseUrl),
            listOf(viewModel.apiKey, viewModel.baseUrl),
        )
        assertFalse(viewModel.autoSave.hasUnsaved)
        assertEquals(listOf(preset), changes)
    }

    @Test
    fun removingTheFormatReportsTheRestOfTheProviderOnlyOnceTheServiceRemovesIt() = runTest {
        api.onRemoveProviderEndpoint = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel(relay, messages.id)
        viewModel.apiKey = "sk-typed"

        viewModel.removeFormat()
        advanceUntilIdle()
        assertEquals(emptyList(), changes)
        assertEquals("sk-messages", viewModel.apiKey)
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())

        api.onRemoveProviderEndpoint = { stored }
        viewModel.removeFormat()
        advanceUntilIdle()

        assertEquals(listOf(stored), changes)
        assertEquals(messages, viewModel.endpoint, "the leaving page keeps its content")
        assertEquals(
            List(2) { Call("removeProviderEndpoint", messages.id) },
            api.calls,
        )
    }

    @Test
    fun updatingAModelSavesItsChangedFieldsAndTracksValidationFailure() = runTest {
        var current = stored
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel()
        val updated =
            viewModel.endpoint.models.first().copy(name = "GPT-4 Omni", contextWindow = 200_000L)

        viewModel.updateModel(updated)
        advanceUntilIdle()

        assertEquals("GPT-4 Omni", viewModel.endpoint.models.first().name)
        assertEquals(200_000L, viewModel.endpoint.models.first().contextWindow)
        assertNull(viewModel.modelSaveFailure)

        val invalid =
            fieldFailure(listOf(violation(Field.ModelContextWindow(0), FieldRule.OUT_OF_RANGE)))
        api.onUpdateProviderEndpoint = { throw ServiceException(invalid) }
        viewModel.updateModel(updated.copy(contextWindow = 0L))
        advanceUntilIdle()

        assertEquals(invalid, viewModel.modelSaveFailure)
        assertEquals(200_000L, viewModel.endpoint.models.first().contextWindow)
    }

    @Test
    fun addingModelsTracksLoadingMetadataState() = runTest {
        val loading = CompletableDeferred<List<Model>>()
        api.onNewModels = { _, _, _ -> loading.await() }
        val viewModel = viewModel()

        viewModel.addModel("o3")
        assertTrue(viewModel.addingModels)
        loading.complete(listOf(sampleModel("o3")))
        advanceUntilIdle()

        assertFalse(viewModel.addingModels)
        assertTrue(viewModel.endpoint.models.any { it.id == "o3" })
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

    private fun builtin() =
        samplePredefinedProvider(
            "openai",
            "gpt-4o",
            formats = listOf(ApiFormat.OPEN_AI_CHAT_COMPLETIONS),
        )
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
