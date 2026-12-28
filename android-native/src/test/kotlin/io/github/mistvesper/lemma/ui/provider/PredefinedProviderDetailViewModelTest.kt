package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.requestTimeoutFailure
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.client.samplePredefinedProvider
import io.github.mistvesper.lemma.client.unauthenticatedFailure
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.UpdateProviderRequest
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
        api.onUpdateProvider = { req ->
            current =
                current.copy(
                    apiKey = req.apiKey ?: current.apiKey,
                    enabled = req.enabled ?: current.enabled,
                )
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

        assertEquals("sk-draft" to true, viewModel.provider.apiKey to viewModel.provider.enabled)
        assertEquals("sk-draft", viewModel.apiKey)
        assertFalse(viewModel.dirty)
        assertEquals(Call("updateProvider", keyRequest("deepseek", "sk-draft")), api.calls.first())
        assertEquals(2, api.calls.size)
    }

    @Test
    fun discardingRestoresTheStoredKeyAndClearingSavesEmptyKey() = runTest {
        val viewModel = viewModel(stored.copy(apiKey = "sk-saved"))
        assertEquals("sk-saved", viewModel.apiKey)
        assertFalse(viewModel.dirty)

        viewModel.apiKey = " sk-saved "
        assertFalse(viewModel.dirty)

        viewModel.apiKey = " sk-other "
        assertTrue(viewModel.dirty)
        viewModel.autoSave.discard()

        assertEquals("sk-saved", viewModel.apiKey)
        assertFalse(viewModel.dirty)

        api.onUpdateProvider = { stored.copy(apiKey = "", enabled = false) }
        viewModel.apiKey = ""
        assertTrue(viewModel.dirty)
        viewModel.autoSave.commit()
        advanceUntilIdle()

        assertEquals("", viewModel.apiKey)
        assertFalse(viewModel.canEnable)
        assertFalse(viewModel.dirty)
        assertEquals(Call("updateProvider", keyRequest("deepseek", "")), api.calls.last())
    }

    @Test
    fun rejectedImmediateChangesRevert() = runTest {
        api.onUpdateProvider = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel(stored.copy(apiKey = "sk-saved", enabled = true))

        viewModel.setEnabled(false)
        advanceUntilIdle()
        assertTrue(viewModel.provider.enabled)
        assertEquals(listOf(engineDisconnectedFailure()), viewModel.failures())
    }

    @Test
    fun theConnectivityCheckUsesTheStoredProviderAndPickedModel() = runTest {
        val rejected = unauthenticatedFailure(FailureReason.ApiKeyInvalid)
        api.onCheckProvider = { _, _ -> throw ServiceException(rejected) }
        val viewModel = viewModel(stored.copy(apiKey = "sk-saved", enabled = true))

        viewModel.pickedCheckModel = "deepseek-v4-pro"
        viewModel.check()
        advanceUntilIdle()

        assertEquals(listOf(Call("checkProvider", "deepseek", "deepseek-v4-pro")), api.calls)
        assertEquals(CheckResult.Failed(failureNotice(rejected)), viewModel.checkResult)
    }

    @Test
    fun failedSaveAndCheckShowTheirReasons() = runTest {
        api.onUpdateProvider = { throw ServiceException(requestTimeoutFailure()) }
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
        assertTrue(api.calls.all { it.name == "updateProvider" })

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
        api.onUpdateProvider = { reply.await() }
        val viewModel = viewModel()

        viewModel.autoSave.commit()
        viewModel.apiKey = "sk-draft"
        viewModel.autoSave.commit()
        viewModel.autoSave.commit()
        advanceUntilIdle()
        reply.complete(stored.copy(apiKey = "sk-draft"))
        advanceUntilIdle()

        assertEquals(listOf("updateProvider"), api.calls.map { it.name })
        assertFalse(viewModel.dirty)
    }

    @Test
    fun aCheckResultBelongsToTheKeyAndModelItRanWith() = runTest {
        val replies = mutableMapOf<String, CompletableDeferred<String>>()
        api.onCheckProvider = { _, model -> replies.getValue(model).await() }
        api.onUpdateProvider = { stored.copy(apiKey = "sk-rotated") }
        replies["deepseek-flash"] = CompletableDeferred()
        replies["deepseek-v4-pro"] = CompletableDeferred()
        val viewModel = viewModel(stored.copy(apiKey = "sk-saved"))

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
    fun switchingTheFormatShowsItsModelsAndDropsTheOldCheck() = runTest {
        val chat = switchable.copy(apiKey = "sk-saved")
        val messages =
            chat.copy(
                apiFormat = ApiFormat.ANTHROPIC_MESSAGES,
                models = listOf(sampleModel("deepseek-v4-pro")),
            )
        api.onUpdateProvider = { messages }
        val viewModel = viewModel(chat)
        viewModel.check()
        advanceUntilIdle()
        assertEquals(CheckResult.Passed, viewModel.checkResult)
        api.calls.clear()

        viewModel.switchFormat(ApiFormat.ANTHROPIC_MESSAGES)
        viewModel.switchFormat(ApiFormat.ANTHROPIC_MESSAGES)
        advanceUntilIdle()

        val request = formatRequest("deepseek", ApiFormat.ANTHROPIC_MESSAGES)
        assertEquals(listOf(Call("updateProvider", request)), api.calls)
        assertEquals(messages, viewModel.provider)
        assertEquals(listOf(messages), changes)
        assertEquals("sk-saved", viewModel.apiKey)
        assertFalse(viewModel.dirty)
        assertEquals("deepseek-v4-pro", viewModel.checkModel)
        assertNull(viewModel.checkResult)
    }

    @Test
    fun aTypedKeyIsSavedBeforeAFormatSwitchAndLaterTypingStays() = runTest {
        var current = switchable.copy(apiKey = "sk-saved")
        val answer = CompletableDeferred<Unit>()
        api.onUpdateProvider = { req ->
            if (req.apiFormat != null) answer.await()
            current =
                current.copy(
                    apiFormat = req.apiFormat ?: current.apiFormat,
                    apiKey = req.apiKey ?: current.apiKey,
                )
            current
        }
        val viewModel = viewModel(current)
        viewModel.apiKey = "sk-dra"

        viewModel.switchFormat(ApiFormat.ANTHROPIC_MESSAGES)
        advanceUntilIdle()
        assertEquals("sk-dra", current.apiKey)
        viewModel.apiKey = "sk-draft"
        answer.complete(Unit)
        advanceUntilIdle()

        assertEquals(ApiFormat.ANTHROPIC_MESSAGES, viewModel.provider.apiFormat)
        assertEquals("sk-draft", viewModel.apiKey)
        assertTrue(viewModel.dirty)
    }

    @Test
    fun aRefusedFormatKeepsTheProvider() = runTest {
        val refused = fieldFailure(listOf(violation(Field.ProviderApiFormat, FieldRule.MALFORMED)))
        api.onUpdateProvider = { throw ServiceException(refused) }
        val viewModel = viewModel(switchable)

        viewModel.switchFormat(ApiFormat.ANTHROPIC_MESSAGES)
        advanceUntilIdle()

        assertEquals(switchable, viewModel.provider)
        assertEquals(listOf(refused), viewModel.failures())
    }
}

/** Why the last saves failed. */
private fun PredefinedProviderDetailViewModel.failures() =
    (autoSave.queue.status as? SaveStatus.Failed)?.causes?.values.orEmpty().toList()

private fun keyRequest(id: String, apiKey: String) = request(id, apiFormat = null, apiKey = apiKey)

private fun formatRequest(id: String, apiFormat: ApiFormat) =
    request(id, apiFormat = apiFormat, apiKey = null)

private fun request(id: String, apiFormat: ApiFormat?, apiKey: String?) =
    UpdateProviderRequest(
        id = id,
        apiFormat = apiFormat,
        name = null,
        baseUrl = null,
        apiKey = apiKey,
        enabled = null,
        apiPath = null,
        modelsPath = null,
        models = null,
    )
