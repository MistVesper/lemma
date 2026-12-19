package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.gen.lemma.v1.ApiFormat
import io.github.mistvesper.gen.lemma.v1.FieldViolation
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.createProviderRequest
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.violation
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
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.allStringResources
import org.jetbrains.compose.resources.StringResource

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
        viewModel.apiFormat = ApiFormat.API_FORMAT_ANTHROPIC
        viewModel.identifier = " my proxy "
        viewModel.name = "  "
        viewModel.apiKey = " sk-1 "
        viewModel.baseUrl = " https://api.example.com "
        viewModel.apiPath = " /v1/messages "

        viewModel.save()
        advanceUntilIdle()

        val expected = createProviderRequest {
            apiFormat = ApiFormat.API_FORMAT_ANTHROPIC
            identifier = "my proxy"
            name = "my proxy"
            baseUrl = "https://api.example.com"
            apiKey = "sk-1"
            apiPath = "/v1/messages"
        }
        assertEquals(listOf(Call("createProvider", expected)), api.calls)
        assertEquals(listOf(stored), created)
        assertEquals(stored, viewModel.created)
    }

    @Test
    fun aNamedProviderKeepsItsNameAndSavesOnce() = runTest {
        val viewModel = viewModel()
        viewModel.identifier = "proxy"
        viewModel.name = " Proxy "
        viewModel.baseUrl = "https://api.example.com"

        viewModel.save()
        viewModel.save()
        advanceUntilIdle()

        val expected = createProviderRequest {
            apiFormat = ApiFormat.API_FORMAT_OPENAI
            identifier = "proxy"
            name = "Proxy"
            baseUrl = "https://api.example.com"
            apiKey = ""
            apiPath = ""
        }
        assertEquals(listOf(Call("createProvider", expected)), api.calls)
    }

    @Test
    fun aViolationOfTheIdentifierShowsUnderTheIdentifierField() = runTest {
        val failure =
            fieldFailure(
                listOf(
                    violation(
                        FieldViolation.Field.FIELD_PROVIDER_IDENTIFIER,
                        FieldViolation.Rule.RULE_TAKEN,
                    )
                )
            )
        api.onCreateProvider = { throw ServiceException(failure) }
        val viewModel = viewModel()
        viewModel.identifier = "openai"
        viewModel.baseUrl = "https://api.example.com/v1"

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
        val failure =
            fieldFailure(
                listOf(
                    violation(
                        FieldViolation.Field.FIELD_PROVIDER_BASE_URL,
                        FieldViolation.Rule.RULE_MALFORMED,
                    )
                )
            )
        api.onCreateProvider = { throw ServiceException(failure) }
        val viewModel = viewModel()
        viewModel.identifier = "openai"
        viewModel.baseUrl = "ftp://files.example.com"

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
                    violation(
                        FieldViolation.Field.FIELD_PROVIDER_IDENTIFIER,
                        FieldViolation.Rule.RULE_REQUIRED,
                    ),
                    violation(FieldViolation.Field.FIELD_MODEL_ID, FieldViolation.Rule.RULE_TAKEN),
                ),
                detail = "duplicate row",
            )
        api.onCreateProvider = { throw ServiceException(failure) }
        val viewModel = viewModel()
        viewModel.identifier = "openai"
        viewModel.baseUrl = "https://api.example.com/v1"

        viewModel.save()
        advanceUntilIdle()

        assertEquals(
            UiText.Lines(
                listOf(
                    UiText.Resource(
                        resource("failure_rule_taken"),
                        listOf(UiText.Resource(resource("failure_field_model_id"))),
                    )
                )
            ),
            viewModel.error?.text,
        )
        assertEquals("duplicate row", viewModel.error?.detail)
        assertEquals(
            fieldText(failure, FieldViolation.Field.FIELD_PROVIDER_IDENTIFIER),
            viewModel.identifierError,
        )
    }

    @Test
    fun aFailureTheEngineDidNotNameShowsAtTheFormLevelWithItsDetail() = runTest {
        val failure = generalFailure("store is locked")
        api.onCreateProvider = { throw ServiceException(failure) }
        val viewModel = viewModel()
        viewModel.identifier = "openai"
        viewModel.baseUrl = "https://api.example.com/v1"

        viewModel.save()
        advanceUntilIdle()

        assertEquals(FailureNotice(failureText(failure), "store is locked"), viewModel.error)
        assertNull(viewModel.identifierError)
        assertNull(viewModel.baseUrlError)
    }

    @Test
    fun aSecondSaveClearsTheViolationsOfTheFirst() = runTest {
        val failure =
            fieldFailure(
                listOf(
                    violation(
                        FieldViolation.Field.FIELD_PROVIDER_BASE_URL,
                        FieldViolation.Rule.RULE_REQUIRED,
                    )
                )
            )
        var failing = true
        api.onCreateProvider = {
            if (failing) throw ServiceException(failure) else sampleProvider("openai")
        }
        val viewModel = viewModel()
        viewModel.identifier = "openai"

        viewModel.save()
        advanceUntilIdle()
        failing = false
        viewModel.baseUrl = "https://api.example.com/v1"
        viewModel.save()
        advanceUntilIdle()

        assertNull(viewModel.baseUrlError)
        assertNull(viewModel.error)
        assertEquals("openai", viewModel.created?.id)
    }
}

private fun resource(name: String): StringResource = Res.allStringResources.getValue(name)
