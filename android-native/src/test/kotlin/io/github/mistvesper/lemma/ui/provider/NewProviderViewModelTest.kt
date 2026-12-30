package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CreateProviderRequest
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureText
import io.github.mistvesper.lemma.i18n.fieldText
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class NewProviderViewModelTest {

    private val api = FakeLemmaApi()
    private val created = mutableListOf<Provider>()

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(StandardTestDispatcher())
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private fun viewModel() = NewProviderViewModel(api) { created += it }

    @Test
    fun savingSendsTheTrimmedFormAndNamesTheProviderAfterItsId() = runTest {
        val stored = sampleProvider("proxy")
        api.onCreateProvider = { stored }
        val viewModel = viewModel()
        viewModel.apiFormat = ApiFormat.ANTHROPIC_MESSAGES
        viewModel.changeIdentifier(" my-proxy ")
        viewModel.name = "  "
        viewModel.apiKey = " sk-1 "
        viewModel.changeBaseUrl(" https://api.example.com ")
        viewModel.apiPath = " /v1/messages "

        viewModel.save()
        advanceUntilIdle()
        viewModel.save()
        advanceUntilIdle()

        val expected =
            CreateProviderRequest(
                apiFormat = ApiFormat.ANTHROPIC_MESSAGES,
                id = "my-proxy",
                name = "my-proxy",
                baseUrl = "https://api.example.com",
                apiKey = "sk-1",
                apiPath = "/v1/messages",
                models = emptyList(),
            )
        assertEquals(listOf(Call("createProvider", expected)), api.calls)
        assertEquals(listOf(stored), created)
        assertEquals(CreateProviderState.Created(stored), viewModel.submission)
    }

    @Test
    fun aNamedProviderKeepsItsNameAndSavesOnce() = runTest {
        val viewModel = viewModel()
        viewModel.changeIdentifier("proxy")
        viewModel.name = " Proxy "
        viewModel.changeBaseUrl("https://api.example.com")

        viewModel.save()
        viewModel.save()
        advanceUntilIdle()

        val expected =
            CreateProviderRequest(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                id = "proxy",
                name = "Proxy",
                baseUrl = "https://api.example.com",
                apiKey = "",
                apiPath = "",
                models = emptyList(),
            )
        assertEquals(listOf(Call("createProvider", expected)), api.calls)
    }

    @Test
    fun aViolationOfTheIdentifierShowsUnderTheIdentifierField() = runTest {
        val failure = fieldFailure(listOf(violation(Field.ProviderIdentifier, FieldRule.TAKEN)))
        api.onCreateProvider = { throw ServiceException(failure) }
        val viewModel = viewModel()
        viewModel.changeIdentifier("openai")
        viewModel.changeBaseUrl("https://api.example.com/v1")

        viewModel.save()
        advanceUntilIdle()

        assertEquals(failureText(failure), viewModel.identifierError)
        assertNull(viewModel.baseUrlError)
        assertNull(viewModel.error)
        assertNull(viewModel.created)
        assertEquals(emptyList(), created)
    }

    @Test
    fun aViolationOfTheBaseUrlShowsUnderTheBaseUrlField() = runTest {
        val failure = fieldFailure(listOf(violation(Field.ProviderBaseUrl, FieldRule.MALFORMED)))
        api.onCreateProvider = { throw ServiceException(failure) }
        val viewModel = viewModel()
        viewModel.changeIdentifier("openai")
        viewModel.changeBaseUrl("ftp://files.example.com")

        viewModel.save()
        advanceUntilIdle()

        assertEquals(failureText(failure), viewModel.baseUrlError)
        assertNull(viewModel.identifierError)
        assertNull(viewModel.error)
    }

    @Test
    fun violationsOfOtherFieldsAndOtherFailuresShowAtTheFormLevel() = runTest {
        val failure =
            fieldFailure(
                listOf(
                    violation(Field.ProviderIdentifier, FieldRule.REQUIRED),
                    violation(Field.ModelId(0), FieldRule.TAKEN),
                ),
                detail = "duplicate row",
            )
        api.onCreateProvider = { throw ServiceException(failure) }
        val viewModel = viewModel()
        viewModel.changeIdentifier("openai")
        viewModel.changeBaseUrl("https://api.example.com/v1")

        viewModel.save()
        advanceUntilIdle()

        assertEquals(
            UiText.Lines(
                listOf(
                    UiText.Resource(
                        R.string.failure_rule_taken,
                        listOf(UiText.Resource(R.string.failure_field_model_id)),
                    )
                )
            ),
            viewModel.error?.text,
        )
        assertEquals("duplicate row", viewModel.error?.detail)
        assertEquals(fieldText(failure, Field.ProviderIdentifier), viewModel.identifierError)
    }

    @Test
    fun aFailureTheEngineDidNotNameShowsAtTheFormLevelWithItsDetail() = runTest {
        val failure = generalFailure("store is locked")
        api.onCreateProvider = { throw ServiceException(failure) }
        val viewModel = viewModel()
        viewModel.changeIdentifier("openai")
        viewModel.changeBaseUrl("https://api.example.com/v1")

        viewModel.save()
        advanceUntilIdle()

        assertEquals(FailureNotice(failureText(failure), "store is locked"), viewModel.error)
        assertNull(viewModel.identifierError)
        assertNull(viewModel.baseUrlError)
    }

    @Test
    fun aSecondSaveClearsTheViolationsOfTheFirst() = runTest {
        val failure = fieldFailure(listOf(violation(Field.ProviderBaseUrl, FieldRule.REQUIRED)))
        var failing = true
        api.onCreateProvider = {
            if (failing) throw ServiceException(failure) else sampleProvider("openai")
        }
        val viewModel = viewModel()
        viewModel.changeIdentifier("openai")

        viewModel.save()
        advanceUntilIdle()
        failing = false
        viewModel.changeBaseUrl("https://api.example.com/v1")
        viewModel.save()
        advanceUntilIdle()

        assertNull(viewModel.baseUrlError)
        assertNull(viewModel.error)
        assertEquals("openai", viewModel.created?.id)
    }

    @Test
    fun editingAFieldClearsItsViolationAndKeepsTheOther() = runTest {
        val failure =
            fieldFailure(
                listOf(
                    violation(Field.ProviderIdentifier, FieldRule.REQUIRED),
                    violation(Field.ProviderBaseUrl, FieldRule.REQUIRED),
                )
            )
        api.onCreateProvider = { throw ServiceException(failure) }
        val viewModel = viewModel()
        viewModel.save()
        advanceUntilIdle()

        viewModel.changeIdentifier("o")
        assertEquals("o", viewModel.identifier)
        assertNull(viewModel.identifierError)
        assertEquals(fieldText(failure, Field.ProviderBaseUrl), viewModel.baseUrlError)

        viewModel.changeBaseUrl("h")
        assertEquals("h", viewModel.baseUrl)
        assertNull(viewModel.baseUrlError)
    }
}
