package io.github.mistvesper.lemma.ui.webprovider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.UpdateWebProviderRequest
import io.github.mistvesper.lemma.core.WebFunction
import io.github.mistvesper.lemma.core.WebProvider
import io.github.mistvesper.lemma.core.WebProviderKind
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.ui.components.AutoSave
import kotlinx.coroutines.launch

/** Explicit load state of the web search & fetch backends screen. */
internal sealed interface WebProviderState {
    data object Loading : WebProviderState

    data class Error(val notice: FailureNotice) : WebProviderState

    data class Ready(val providers: List<WebProvider>) : WebProviderState
}

/**
 * Loads web backends and saves their keys, enabled flags, and priority orders one at a time. Typed
 * keys and chosen orders stay on the page until the engine stores them.
 */
internal class WebProviderViewModel(private val api: LemmaApi) : ViewModel() {
    var state by mutableStateOf<WebProviderState>(WebProviderState.Loading)
        private set

    private var apiKeys by mutableStateOf<Map<String, String>>(emptyMap())
    private var orders by mutableStateOf<Map<WebFunction, List<String>>>(emptyMap())

    val autoSave =
        AutoSave(
            viewModelScope,
            { apiKeys },
            { apiKeys.keys.any(::hasUnsavedKey) },
            ::commitKeys,
            ::dropDrafts,
        )

    val providers: List<WebProvider>
        get() = (state as? WebProviderState.Ready)?.providers.orEmpty()

    val searchProviders: List<WebProvider>
        get() =
            providers
                .filter { it.kind != WebProviderKind.NATIVE }
                .sortedBy { orders[WebFunction.SEARCH]?.indexOf(it.id) ?: it.searchRank }

    val fetchProviders: List<WebProvider>
        get() = providers.sortedBy { orders[WebFunction.FETCH]?.indexOf(it.id) ?: it.fetchRank }

    init {
        load()
    }

    /** Retries loading web backends after a load failure. */
    fun retry() {
        if (state !is WebProviderState.Error) return
        load()
    }

    fun apiKey(id: String) = apiKeys[id] ?: find(id)?.apiKey.orEmpty()

    fun hasUnsavedKey(id: String): Boolean {
        val provider = find(id) ?: return false
        return apiKeys[id]?.let { it.trim() != provider.apiKey } == true
    }

    /** Whether backend [id] works without a key or has one, which a typed one becomes first. */
    fun canEnable(id: String): Boolean =
        find(id)?.kind == WebProviderKind.NATIVE || apiKey(id).isNotBlank()

    fun setApiKey(id: String, value: String) {
        apiKeys = apiKeys + (id to value)
    }

    /** Saves the typed key of [id]; an empty one turns the backend off. */
    private fun commitApiKey(id: String) {
        if (hasUnsavedKey(id) || autoSave.queue.isBusy) {
            autoSave.queue.commit(keyOf(id)) { saveApiKey(id) }
        } else {
            autoSave.queue.discard(keyOf(id))
            apiKeys = apiKeys - id
        }
    }

    /** Turns backend [id] on or off once its typed key is stored. */
    fun setEnabled(id: String, enabled: Boolean) {
        if (enabled && !canEnable(id)) return
        if (!hasUnsavedKey(id)) {
            commitEnabled(id, enabled)
            return
        }
        commitApiKey(id)
        viewModelScope.launch {
            autoSave.queue.flush()
            if (!autoSave.queue.hasFailed(keyOf(id))) commitEnabled(id, enabled)
        }
    }

    fun move(function: WebFunction, id: String, direction: Int) {
        val ids =
            (if (function == WebFunction.SEARCH) searchProviders else fetchProviders)
                .map { it.id }
                .toMutableList()
        val from = ids.indexOf(id)
        val to = from + direction
        if (from < 0 || to !in ids.indices) return
        ids.add(to, ids.removeAt(from))
        orders = orders + (function to ids)
        autoSave.queue.commit("order:$function") { saveOrder(function) }
    }

    private fun commitEnabled(id: String, enabled: Boolean) {
        autoSave.queue.commit("enabled:$id") {
            find(id)?.let { current ->
                store(current.copy(enabled = enabled))
                try {
                    store(
                        api.updateWebProvider(
                            UpdateWebProviderRequest(id = id, apiKey = null, enabled = enabled)
                        )
                    )
                } catch (e: ServiceException) {
                    store(current)
                    throw e
                }
            }
        }
    }

    private suspend fun saveApiKey(id: String) {
        val sent = apiKeys[id]
        if (sent != null && hasUnsavedKey(id)) {
            store(
                api.updateWebProvider(
                    UpdateWebProviderRequest(id = id, apiKey = sent.trim(), enabled = null)
                )
            )
        }
        if (apiKeys[id] == sent) apiKeys = apiKeys - id
    }

    private suspend fun saveOrder(function: WebFunction) {
        val sent = orders[function] ?: return
        state = WebProviderState.Ready(api.setWebProviderOrder(function, sent))
        if (orders[function] == sent) orders = orders - function
    }

    private fun commitKeys() = apiKeys.keys.forEach(::commitApiKey)

    private fun dropDrafts() {
        apiKeys = emptyMap()
        orders = emptyMap()
    }

    private fun load() {
        state = WebProviderState.Loading
        viewModelScope.launch {
            state =
                try {
                    WebProviderState.Ready(api.listWebProviders())
                } catch (e: ServiceException) {
                    WebProviderState.Error(failureNotice(e.failure))
                }
        }
    }

    private fun find(id: String): WebProvider? = providers.find { it.id == id }

    private fun keyOf(id: String) = "key:$id"

    private fun store(changed: WebProvider) {
        state = WebProviderState.Ready(providers.map { if (it.id == changed.id) changed else it })
    }
}
