package io.github.mistvesper.lemma.ui.webprovider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.gen.lemma.v1.SetWebProviderOrderRequest
import io.github.mistvesper.gen.lemma.v1.WebProvider
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.updateWebProviderRequest
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.errorText
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Explicit load state of the web search & fetch backends screen. */
internal sealed interface WebProviderState {
    data object Loading : WebProviderState

    data class Error(val error: UiText) : WebProviderState

    data class Ready(val providers: List<WebProvider>) : WebProviderState
}

/** Loads web backends and serializes key, enable, and priority order updates. */
internal class WebProviderViewModel(private val api: LemmaApi) : ViewModel() {
    private val mutationMutex = Mutex()

    var state by mutableStateOf<WebProviderState>(WebProviderState.Loading)
        private set

    var actionError by mutableStateOf<UiText?>(null)
        private set

    private var apiKeys by mutableStateOf<Map<String, String>>(emptyMap())
    private var saving by mutableStateOf<Set<String>>(emptySet())

    val providers: List<WebProvider>
        get() = (state as? WebProviderState.Ready)?.providers.orEmpty()

    val searchProviders: List<WebProvider>
        get() =
            providers.filter { it.kind != WebProvider.Kind.KIND_NATIVE }.sortedBy { it.searchRank }

    val fetchProviders: List<WebProvider>
        get() = providers.sortedBy { it.fetchRank }

    init {
        load()
    }

    /** Retries loading web backends after a load failure. */
    fun retry() {
        if (state !is WebProviderState.Error) return
        load()
    }

    fun apiKey(id: String) = apiKeys[id] ?: providers.find { it.id == id }?.apiKey.orEmpty()

    fun hasUnsavedKey(id: String): Boolean {
        val provider = providers.find { it.id == id } ?: return false
        return apiKeys[id]?.let { it.trim() != provider.apiKey } == true
    }

    fun isSaving(id: String) = id in saving

    fun setApiKey(id: String, value: String) {
        apiKeys = apiKeys + (id to value)
    }

    fun discardApiKey(id: String) {
        apiKeys = apiKeys - id
    }

    fun saveApiKey(id: String) {
        if (!hasUnsavedKey(id) || id in saving) return
        val apiKey = apiKeys.getValue(id).trim()
        saving = saving + id
        actionError = null
        viewModelScope.launch {
            try {
                val saved =
                    api.updateWebProvider(
                        updateWebProviderRequest {
                            this.id = id
                            this.apiKey = apiKey
                        }
                    )
                store(saved)
                apiKeys = apiKeys - id
            } catch (e: ServiceException) {
                actionError = errorText(e.failure)
            } finally {
                saving = saving - id
            }
        }
    }

    fun setEnabled(id: String, enabled: Boolean) {
        actionError = null
        viewModelScope.launch {
            mutationMutex.withLock {
                val current = providers.find { it.id == id } ?: return@withLock
                if (
                    enabled &&
                        current.kind != WebProvider.Kind.KIND_NATIVE &&
                        current.apiKey.isBlank()
                ) {
                    return@withLock
                }
                store(current.copy { this.enabled = enabled })
                try {
                    val saved =
                        api.updateWebProvider(
                            updateWebProviderRequest {
                                this.id = id
                                this.enabled = enabled
                            }
                        )
                    store(saved)
                } catch (e: ServiceException) {
                    store(current)
                    actionError = errorText(e.failure)
                }
            }
        }
    }

    fun move(function: SetWebProviderOrderRequest.Function, id: String, direction: Int) {
        actionError = null
        viewModelScope.launch {
            mutationMutex.withLock {
                val ordered =
                    if (function == SetWebProviderOrderRequest.Function.FUNCTION_SEARCH) {
                        searchProviders
                    } else {
                        fetchProviders
                    }
                val from = ordered.indexOfFirst { it.id == id }
                val to = from + direction
                if (from < 0 || to !in ordered.indices) return@withLock
                val ids = ordered.map { it.id }.toMutableList()
                ids.add(to, ids.removeAt(from))
                try {
                    state = WebProviderState.Ready(api.setWebProviderOrder(function, ids))
                } catch (e: ServiceException) {
                    actionError = errorText(e.failure)
                }
            }
        }
    }

    private fun load() {
        state = WebProviderState.Loading
        viewModelScope.launch {
            state =
                try {
                    WebProviderState.Ready(api.listWebProviders())
                } catch (e: ServiceException) {
                    WebProviderState.Error(errorText(e.failure))
                }
        }
    }

    private fun store(changed: WebProvider) {
        val current = (state as WebProviderState.Ready).providers
        state = WebProviderState.Ready(current.map { if (it.id == changed.id) changed else it })
    }
}
