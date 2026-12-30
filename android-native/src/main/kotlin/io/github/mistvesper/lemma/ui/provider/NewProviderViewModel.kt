package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CreateProviderRequest
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.fieldText
import io.github.mistvesper.lemma.i18n.otherNotice
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlinx.coroutines.launch

private val INLINE_FIELDS =
    setOf(
        Field.ProviderIdentifier,
        Field.ProviderBaseUrl,
    )

/**
 * The form that creates a provider; the engine checks the ID and the base URL, and a blank name
 * saves the ID as the name. [onCreate] receives the stored provider.
 */
internal class NewProviderViewModel(
    private val api: LemmaApi,
    private val onCreate: (Provider) -> Unit,
) : ViewModel() {

    var apiFormat by mutableStateOf(ApiFormat.OPEN_AI_CHAT_COMPLETIONS)
    var name by mutableStateOf("")
    var apiKey by mutableStateOf("")
    var apiPath by mutableStateOf("")

    var identifier by mutableStateOf("")
        private set

    var baseUrl by mutableStateOf("")
        private set

    var submission by mutableStateOf<CreateProviderState>(CreateProviderState.Editing)
        private set

    val saving: Boolean
        get() = submission is CreateProviderState.Saving

    val identifierError: UiText?
        get() = refused?.identifierError

    val baseUrlError: UiText?
        get() = refused?.baseUrlError

    /** What the last save reported apart from the fields shown inline. */
    val error: FailureNotice?
        get() = refused?.error

    val created: Provider?
        get() = (submission as? CreateProviderState.Created)?.provider

    private val refused: CreateProviderState.Refused?
        get() = submission as? CreateProviderState.Refused

    private var nextAttempt = 0L

    fun changeIdentifier(value: String) {
        identifier = value
        refused?.let { submission = it.copy(identifierError = null) }
    }

    fun changeBaseUrl(value: String) {
        baseUrl = value
        refused?.let { submission = it.copy(baseUrlError = null) }
    }

    /** Creates the provider unless it is being created or already stored. */
    fun save() {
        if (saving || created != null) return
        submission = CreateProviderState.Saving
        val id = identifier.trim()
        viewModelScope.launch {
            try {
                val provider =
                    api.createProvider(
                        CreateProviderRequest(
                            apiFormat = this@NewProviderViewModel.apiFormat,
                            id = id,
                            name = this@NewProviderViewModel.name.trim().ifEmpty { id },
                            baseUrl = this@NewProviderViewModel.baseUrl.trim(),
                            apiKey = this@NewProviderViewModel.apiKey.trim(),
                            apiPath = this@NewProviderViewModel.apiPath.trim(),
                            models = emptyList(),
                        )
                    )
                onCreate(provider)
                submission = CreateProviderState.Created(provider)
            } catch (e: ServiceException) {
                submission = refusal(e.failure)
            }
        }
    }

    private fun refusal(failure: ClientFailure) =
        CreateProviderState.Refused(
            attemptId = ++nextAttempt,
            identifierError = fieldText(failure, Field.ProviderIdentifier),
            baseUrlError = fieldText(failure, Field.ProviderBaseUrl),
            error = otherNotice(failure, INLINE_FIELDS),
        )
}
