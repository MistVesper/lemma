package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.applied
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.requestTimeoutFailure
import io.github.mistvesper.lemma.client.sampleEndpoint
import io.github.mistvesper.lemma.client.sampleEndpointId
import io.github.mistvesper.lemma.client.samplePredefinedProvider
import io.github.mistvesper.lemma.client.unauthenticatedFailure
import io.github.mistvesper.lemma.client.withEndpoints
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.i18n.failureNotice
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
class PredefinedProviderDetailViewModelTest {

    private val stored = samplePredefinedProvider("deepseek", "deepseek-flash", "deepseek-v4-pro")
    private val switchable =
        samplePredefinedProvider(
            "deepseek",
            "deepseek-flash",
            formats = listOf(ApiFormat.OPEN_AI_CHAT_COMPLETIONS, ApiFormat.ANTHROPIC_MESSAGES),
        )
    private val api = FakeLemmaApi()
    private val changes = mutableListOf<Provider>()

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(StandardTestDispatcher())
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private fun viewModel(provider: Provider = stored) =
        PredefinedProviderDetailViewModel(api, provider) { changes += it }

    @Test
    fun enablingSavesTheTypedKeyFirst() = runTest {
        var current = stored
        api.onUpdateProviderEndpoint = { req ->
            current = current.applied(req)
            current
        }
        val viewModel = viewModel()
        viewModel.setEnabled(true)
        advanceUntilIdle()
        assertFalse(viewModel.canEnable)
        assertEquals(emptyList(), api.calls)

        viewModel.apiKey = " sk-draft "
        assertTrue(viewModel.canEnable)
        viewModel.setEnabled(true)
        advanceUntilIdle()

        assertEquals("sk-draft" to true, viewModel.endpoint.apiKey to viewModel.endpoint.enabled)
        assertEquals("sk-draft", viewModel.apiKey)
        assertFalse(viewModel.dirty)
        assertEquals(Call("updateProviderEndpoint", keyRequest("sk-draft")), api.calls.first())
        assertEquals(2, api.calls.size)
    }

    @Test
    fun discardingRestoresTheStoredKeyAndClearingSavesEmptyKey() = runTest {
        val viewModel = viewModel(stored.withEndpoints { copy(apiKey = "sk-saved") })
        assertEquals("sk-saved", viewModel.apiKey)
        assertFalse(viewModel.dirty)

        viewModel.apiKey = " sk-saved "
        assertFalse(viewModel.dirty)

        viewModel.apiKey = " sk-other "
        assertTrue(viewModel.dirty)
        viewModel.autoSave.discard()

        assertEquals("sk-saved", viewModel.apiKey)
        assertFalse(viewModel.dirty)

        api.onUpdateProviderEndpoint = {
            stored.withEndpoints { copy(apiKey = "", enabled = false) }
        }
        viewModel.apiKey = ""
        assertTrue(viewModel.dirty)
        viewModel.autoSave.commit()
        advanceUntilIdle()

        assertEquals("", viewModel.apiKey)
        assertFalse(viewModel.canEnable)
        assertFalse(viewModel.dirty)
        assertEquals(Call("updateProviderEndpoint", keyRequest("")), api.calls.last())
    }

    @Test
    fun rejectedImmediateChangesRevert() = runTest {
        api.onUpdateProviderEndpoint = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel =
            viewModel(stored.withEndpoints { copy(apiKey = "sk-saved", enabled = true) })

        viewModel.setEnabled(false)
        advanceUntilIdle()
        assertTrue(viewModel.endpoint.enabled)
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
    }

    @Test
    fun theConnectivityCheckUsesTheStoredProviderAndPickedModel() = runTest {
        val rejected = unauthenticatedFailure(FailureReason.ApiKeyInvalid)
        api.onCheckProvider = { _, _ -> throw ServiceException(rejected) }
        val viewModel =
            viewModel(stored.withEndpoints { copy(apiKey = "sk-saved", enabled = true) })

        viewModel.pickedCheckModel = "deepseek-v4-pro"
        viewModel.check()
        advanceUntilIdle()

        assertEquals(listOf(Call("checkProvider", DEEPSEEK_MESSAGES, "deepseek-v4-pro")), api.calls)
        assertEquals(CheckResult.Failed(failureNotice(rejected)), viewModel.checkResult)
    }

    @Test
    fun failedSaveAndCheckShowTheirReasons() = runTest {
        api.onUpdateProviderEndpoint = { throw ServiceException(requestTimeoutFailure()) }
        api.onCheckProvider = { _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()

        viewModel.apiKey = "sk-draft"
        viewModel.autoSave.commit()
        advanceUntilIdle()
        assertEquals(listOf(requestTimeoutFailure()), viewModel.failures())
        assertTrue(viewModel.dirty)

        viewModel.check()
        advanceUntilIdle()
        assertNull(viewModel.checkResult)
        assertTrue(api.calls.all { it.name == "updateProviderEndpoint" })

        viewModel.autoSave.discard()
        viewModel.check()
        advanceUntilIdle()
        assertEquals(
            CheckResult.Failed(failureNotice(engineDisconnectedFailure())),
            viewModel.checkResult,
        )
    }

    @Test
    fun aProviderWithoutModelsCannotCheck() = runTest {
        val viewModel = viewModel(samplePredefinedProvider("deepseek"))

        viewModel.pickedCheckModel = "unknown"
        viewModel.check()
        advanceUntilIdle()

        assertNull(viewModel.checkModel)
        assertNull(viewModel.checkResult)
        assertEquals(emptyList(), api.calls)
    }

    @Test
    fun savingNeedsAnEditAndRunsOneAtATime() = runTest {
        val reply = CompletableDeferred<Provider>()
        api.onUpdateProviderEndpoint = { reply.await() }
        val viewModel = viewModel()

        viewModel.autoSave.commit()
        viewModel.apiKey = "sk-draft"
        viewModel.autoSave.commit()
        viewModel.autoSave.commit()
        advanceUntilIdle()
        reply.complete(stored.withEndpoints { copy(apiKey = "sk-draft") })
        advanceUntilIdle()

        assertEquals(listOf("updateProviderEndpoint"), api.calls.map { it.name })
        assertFalse(viewModel.dirty)
    }

    @Test
    fun aCheckResultBelongsToTheKeyAndModelItRanWith() = runTest {
        val replies = mutableMapOf<String, CompletableDeferred<String>>()
        api.onCheckProvider = { _, model -> replies.getValue(model).await() }
        api.onUpdateProviderEndpoint = { stored.withEndpoints { copy(apiKey = "sk-rotated") } }
        replies["deepseek-flash"] = CompletableDeferred()
        replies["deepseek-v4-pro"] = CompletableDeferred()
        val viewModel = viewModel(stored.withEndpoints { copy(apiKey = "sk-saved") })

        viewModel.check()
        advanceUntilIdle()
        viewModel.pickedCheckModel = "deepseek-v4-pro"
        viewModel.check()
        advanceUntilIdle()
        replies.getValue("deepseek-flash").complete("upstream 500")
        replies.getValue("deepseek-v4-pro").complete("")
        advanceUntilIdle()
        assertEquals(CheckResult.Passed, viewModel.checkResult)

        viewModel.apiKey = "sk-rotated"
        assertNull(viewModel.checkResult)
        viewModel.autoSave.commit()
        advanceUntilIdle()
        assertNull(viewModel.checkResult)
    }

    @Test
    fun anotherEndpointOpensWithItsOwnKeyFlagAndModelsAndSendsNothing() = runTest {
        val chat = sampleEndpoint("deepseek", "deepseek-flash", enabled = false, apiKey = "")
        val messages =
            sampleEndpoint(
                "deepseek",
                "deepseek-v4-pro",
                apiFormat = ApiFormat.ANTHROPIC_MESSAGES,
                apiKey = "sk-messages",
            )
        val viewModel = viewModel(stored.copy(endpoints = listOf(chat, messages)))
        assertEquals(messages, viewModel.endpoint, "the first enabled endpoint opens")
        viewModel.check()
        advanceUntilIdle()
        assertEquals(CheckResult.Passed, viewModel.checkResult)
        api.calls.clear()

        viewModel.openEndpoint(ApiFormat.OPEN_AI_CHAT_COMPLETIONS)
        advanceUntilIdle()

        assertEquals(chat, viewModel.endpoint)
        assertEquals("", viewModel.apiKey)
        assertFalse(viewModel.canEnable)
        assertFalse(viewModel.dirty)
        assertEquals("deepseek-flash", viewModel.checkModel)
        assertNull(viewModel.checkResult)
        assertEquals(emptyList(), api.calls)
        assertEquals(emptyList(), changes)
    }

    @Test
    fun aTypedKeyIsSavedOnItsEndpointBeforeAnotherOneOpens() = runTest {
        var current = switchable
        api.onUpdateProviderEndpoint = { req -> current.applied(req).also { current = it } }
        val viewModel = viewModel(current)
        viewModel.apiKey = "sk-draft"

        viewModel.openEndpoint(ApiFormat.ANTHROPIC_MESSAGES)
        advanceUntilIdle()

        val request = emptyUpdate(sampleEndpointId("deepseek")).copy(apiKey = "sk-draft")
        assertEquals(listOf(Call("updateProviderEndpoint", request)), api.calls)
        assertEquals(listOf("sk-draft", ""), current.endpoints.map { it.apiKey })
        assertEquals(DEEPSEEK_MESSAGES, viewModel.endpoint.id)
        assertEquals("", viewModel.apiKey)
    }

    @Test
    fun aRefusedKeyKeepsItsEndpointOpen() = runTest {
        api.onUpdateProviderEndpoint = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel(switchable)
        viewModel.apiKey = "sk-draft"

        viewModel.openEndpoint(ApiFormat.ANTHROPIC_MESSAGES)
        advanceUntilIdle()

        assertEquals(ApiFormat.OPEN_AI_CHAT_COMPLETIONS, viewModel.endpoint.apiFormat)
        assertEquals("sk-draft", viewModel.apiKey)
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
    }
}

private const val DEEPSEEK_MESSAGES = "deepseek:anthropic-messages"

/** Why the last saves failed. */
private fun PredefinedProviderDetailViewModel.failures() =
    (autoSave.queue.status as? SaveStatus.Failed)?.causes?.values.orEmpty().toList()

private fun keyRequest(apiKey: String) = emptyUpdate(DEEPSEEK_MESSAGES).copy(apiKey = apiKey)
