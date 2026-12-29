package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderEndpoint
import io.github.mistvesper.lemma.ui.components.AutoSave
import kotlinx.coroutines.launch

/** Edits the API key and enabled flag of the open endpoint of one built-in provider. */
internal class PredefinedProviderDetailViewModel(
    private val api: LemmaApi,
    initial: Provider,
    private val onChange: (Provider) -> Unit,
) : ViewModel() {
    val autoSave: AutoSave =
        AutoSave(viewModelScope, { apiKey }, { dirty }, ::commitKey, ::showStored)

    private val writes: ProviderWrites =
        ProviderWrites(api, autoSave.queue, { provider }, ::show, { dirty }, ::saveKey)

    var provider by mutableStateOf(initial)
        private set

    private var apiFormat by mutableStateOf(initial.initialFormat())

    /** The endpoint the page shows and changes. */
    val endpoint: ProviderEndpoint
        get() = provider.endpointFor(apiFormat)

    var apiKey: String by mutableStateOf(endpoint.apiKey)

    var pickedCheckModel by mutableStateOf<String?>(null)

    val dirty: Boolean
        get() = apiKey.trim() != endpoint.apiKey

    /** Whether there is a key to enable the provider with, which a typed one becomes first. */
    val canEnable: Boolean
        get() = apiKey.isNotBlank()

    private val check =
        ProviderCheck(
            api,
            viewModelScope,
            { endpoint },
            { pickedCheckModel },
            writes::storeDrafts,
        ) {
            listOf(!dirty, endpoint.apiKey, endpoint.id).joinToString("\n")
        }

    val checkModel: String?
        get() = check.model

    val checkResult: CheckResult?
        get() = check.result

    /** Saves the typed key, or shows the stored one without the added spaces. */
    private fun commitKey(): Unit = writes.commitDrafts(onUnchanged = ::showStored)

    private suspend fun saveKey() {
        val sent = apiKey
        if (dirty) {
            show(api.updateProviderEndpoint(emptyUpdate(endpoint.id).copy(apiKey = sent.trim())))
            check.clear()
        }
        if (apiKey == sent) showStored()
    }

    fun setEnabled(enabled: Boolean) {
        if (enabled && !canEnable) return
        afterDrafts {
            writes.update("enabled", endpoint.id, { it.copy(enabled = enabled) }) { changed ->
                emptyUpdate(changed.id).copy(enabled = changed.enabled)
            }
        }
    }

    /** Opens the endpoint for [apiFormat], which has its own key, enabled flag, and models. */
    fun openEndpoint(apiFormat: ApiFormat) = afterDrafts {
        this.apiFormat = apiFormat
        check.clear()
        showStored()
    }

    fun check() = check.run()

    /** Runs [action] once the typed key is stored, and not at all when it is refused. */
    private fun afterDrafts(action: () -> Unit) {
        if (dirty) viewModelScope.launch { if (writes.storeDrafts()) action() } else action()
    }

    private fun showStored() {
        apiKey = endpoint.apiKey
    }

    private fun show(changed: Provider) {
        provider = changed
        onChange(changed)
    }
}
