package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.gen.lemma.v1.ApiFormat
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.FieldViolation
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.createProviderRequest
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.fieldText
import io.github.mistvesper.lemma.i18n.otherText
import kotlinx.coroutines.launch

private val INLINE_FIELDS =
    setOf(
        FieldViolation.Field.FIELD_PROVIDER_IDENTIFIER,
        FieldViolation.Field.FIELD_PROVIDER_BASE_URL,
    )

/**
 * The form that creates a provider; the engine checks the ID and the base URL, and a blank name
 * saves the ID as the name. [onCreate] and [created] receive the stored provider.
 */
internal class NewProviderViewModel(
    private val api: LemmaApi,
    private val onCreate: (Provider) -> Unit,
) : ViewModel() {

    var apiFormat by mutableStateOf(ApiFormat.API_FORMAT_OPENAI)
    var identifier by mutableStateOf("")
    var name by mutableStateOf("")
    var apiKey by mutableStateOf("")
    var baseUrl by mutableStateOf("")
    var apiPath by mutableStateOf("")

    var saving by mutableStateOf(false)
        private set

    /** The violation the last save reported for the identifier; null when it reported none. */
    var identifierError by mutableStateOf<UiText?>(null)
        private set

    /** The violation the last save reported for the base URL; null when it reported none. */
    var baseUrlError by mutableStateOf<UiText?>(null)
        private set

    /** What the last save reported apart from the fields shown inline. */
    var error by mutableStateOf<FailureNotice?>(null)
        private set

    /** The stored provider once saving succeeds, which opens its page. */
    var created by mutableStateOf<Provider?>(null)
        private set

    fun save() {
        if (saving) return
        saving = true
        identifierError = null
        baseUrlError = null
        error = null
        val id = identifier.trim()
        viewModelScope.launch {
            try {
                val provider =
                    api.createProvider(
                        createProviderRequest {
                            apiFormat = this@NewProviderViewModel.apiFormat
                            identifier = id
                            name = this@NewProviderViewModel.name.trim().ifEmpty { id }
                            baseUrl = this@NewProviderViewModel.baseUrl.trim()
                            apiKey = this@NewProviderViewModel.apiKey.trim()
                            apiPath = this@NewProviderViewModel.apiPath.trim()
                        }
                    )
                onCreate(provider)
                created = provider
            } catch (e: ServiceException) {
                show(e.failure)
            } finally {
                saving = false
            }
        }
    }

    private fun show(failure: Failure) {
        identifierError = fieldText(failure, FieldViolation.Field.FIELD_PROVIDER_IDENTIFIER)
        baseUrlError = fieldText(failure, FieldViolation.Field.FIELD_PROVIDER_BASE_URL)
        error = otherText(failure, INLINE_FIELDS)?.let { FailureNotice(it, failure.detail) }
    }
}
