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

/** One use of the sheet adding a format, which its attempt ID tells from the uses closed before. */
internal sealed interface FormatAdditionState {
    data object Closed : FormatAdditionState

    /** The formats [provider] lacks are offered; [error] tells why the last addition failed. */
    data class Choosing(
        val attemptId: Long,
        val provider: Provider,
        val baseUrl: String,
        val error: FailureNotice? = null,
    ) : FormatAdditionState

    data class Adding(
        val attemptId: Long,
        val provider: Provider,
        val baseUrl: String,
        val format: ApiFormat,
    ) : FormatAdditionState

    /** The endpoint just added, until its page opens and calls [FormatAddition.finish]. */
    data class Added(val endpointId: String) : FormatAdditionState
}

/**
 * The choice of another API format for a custom provider, which [onAdded] receives with the new
 * endpoint even when the sheet was closed meanwhile.
 */
internal class FormatAddition(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val onAdded: (Provider) -> Unit,
) {
    private var nextAttempt = 0L

    var state by mutableStateOf<FormatAdditionState>(FormatAdditionState.Closed)
        private set

    /** Offers the formats [provider] lacks, whose endpoint starts with [baseUrl]. */
    fun open(provider: Provider, baseUrl: String) {
        state = FormatAdditionState.Choosing(++nextAttempt, provider, baseUrl)
    }

    fun close() {
        state = FormatAdditionState.Closed
    }

    /** Adds [format] to the provider on offer. */
    fun add(format: ApiFormat) {
        val choosing = state as? FormatAdditionState.Choosing ?: return
        val attempt =
            FormatAdditionState.Adding(
                choosing.attemptId,
                choosing.provider,
                choosing.baseUrl,
                format,
            )
        state = attempt
        scope.launch {
            try {
                val changed =
                    api.addProviderEndpoint(
                        AddProviderEndpointRequest(attempt.provider.id, format, attempt.baseUrl)
                    )
                onAdded(changed)
                if (state == attempt) {
                    val added = changed.endpoints.first { it.apiFormat == format }
                    state = FormatAdditionState.Added(added.id)
                }
            } catch (e: ServiceException) {
                if (state == attempt) state = choosing.copy(error = failureNotice(e.failure))
            }
        }
    }

    /** Ends the addition once the page of the added endpoint opens. */
    fun finish() {
        if (state is FormatAdditionState.Added) state = FormatAdditionState.Closed
    }
}
