package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.AddProviderEndpointRequest
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * The choice of another API format for a custom provider, which [onAdded] receives with the new
 * endpoint.
 */
internal class FormatAddition(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val onAdded: (Provider) -> Unit,
) {
    private var baseUrl = ""

    /** The provider that gets a format; null while nothing is chosen. */
    var provider by mutableStateOf<Provider?>(null)
        private set

    var adding by mutableStateOf(false)
        private set

    /** Why the last addition failed. */
    var error by mutableStateOf<FailureNotice?>(null)
        private set

    /** The endpoint just added, until its page opens and calls [finish]. */
    var addedEndpointId by mutableStateOf<String?>(null)
        private set

    /** Offers the formats [provider] lacks, whose endpoint starts with [baseUrl]. */
    fun open(provider: Provider, baseUrl: String) {
        this.provider = provider
        this.baseUrl = baseUrl
        error = null
    }

    fun close() {
        provider = null
    }

    fun add(format: ApiFormat) {
        val target = provider ?: return
        if (adding) return
        adding = true
        error = null
        scope.launch {
            try {
                val changed =
                    api.addProviderEndpoint(AddProviderEndpointRequest(target.id, format, baseUrl))
                onAdded(changed)
                close()
                addedEndpointId = changed.endpoints.first { it.apiFormat == format }.id
            } catch (e: ServiceException) {
                error = failureNotice(e.failure)
            } finally {
                adding = false
            }
        }
    }

    fun finish() {
        addedEndpointId = null
    }
}
