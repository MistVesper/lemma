package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderEndpoint
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.fieldText
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.ui.components.AutoSave
import kotlinx.coroutines.launch

/**
 * Edits the endpoint [endpointId] of a built-in or custom provider directly over core [Provider]
 * and [Model] messages, building the models it adds with the engine. [onChange] receives the
 * changed provider, and [onDelete] the ID of a deleted one.
 */
internal class ProviderDetailViewModel(
    private val api: LemmaApi,
    initial: Provider,
    private val endpointId: String,
    private val onChange: (Provider) -> Unit,
    private val onDelete: (String) -> Unit,
) : ViewModel() {
    val autoSave: AutoSave =
        AutoSave(
            viewModelScope,
            { Triple(apiKey, baseUrl, apiPath) },
            { dirty },
            ::commitConnection,
            ::dropDrafts,
        )

    private val writes: ProviderWrites =
        ProviderWrites(api, autoSave.queue, { provider }, ::show, { dirty }, ::saveConnection)

    val rename = ProviderRename(api, autoSave.queue, { provider }, ::show)

    val formats = FormatAddition(api, viewModelScope, ::show)

    var provider by mutableStateOf(initial)
        private set

    /** The endpoint the page shows and changes. */
    val endpoint: ProviderEndpoint
        get() = provider.endpoints.first { it.id == endpointId }

    var apiKey: String by mutableStateOf(endpoint.apiKey)
    var baseUrl: String by mutableStateOf(endpoint.baseUrl)
        private set

    var apiPath: String by mutableStateOf(endpoint.apiPath)

    /** Why the last addition of models failed. */
    private var addModelError by mutableStateOf<FailureNotice?>(null)
    private var pendingAdditions = 0

    /** Whether new model metadata is currently being fetched from the engine. */
    var addingModels by mutableStateOf(false)
        private set

    /** Why the last model list save failed; null after a later save starts or succeeds. */
    var modelSaveFailure by mutableStateOf<ClientFailure?>(null)
        private set

    /** Why the last addition and the last fetch of models failed. */
    val errors: List<FailureNotice>
        get() =
            listOfNotNull(addModelError, (fetchState as? ModelFetchState.Failed)?.notice).distinct()

    /** The violation the last save reported for the base URL; null when it reported none. */
    var baseUrlError by mutableStateOf<UiText?>(null)
        private set

    var pickedCheckModel by mutableStateOf<String?>(null)

    var fetchState by mutableStateOf<ModelFetchState>(ModelFetchState.Idle)
        private set

    /** Whether the typed connection differs from the stored one. */
    val dirty: Boolean
        get() =
            apiKey.trim() != endpoint.apiKey ||
                baseUrl.trim() != endpoint.baseUrl ||
                apiPath.trim() != endpoint.apiPath

    /** Whether the endpoint has the API key it needs, which a typed one becomes first. */
    val canEnable: Boolean
        get() = !provider.builtin || apiKey.isNotBlank()

    private val check =
        ProviderCheck(
            api,
            viewModelScope,
            { endpoint },
            { pickedCheckModel },
            writes::storeDrafts,
        ) {
            listOf(!dirty, endpoint.apiKey, endpoint.baseUrl, endpoint.apiPath).joinToString("\n")
        }

    val checkModel: String?
        get() = check.model

    val checkResult: CheckResult?
        get() = check.result

    /** Saves the typed connection, or shows the stored one without the added spaces. */
    private fun commitConnection(): Unit = writes.commitDrafts(onUnchanged = ::showStored)

    private suspend fun saveConnection() {
        val sent = Triple(apiKey, baseUrl, apiPath)
        baseUrlError = null
        if (dirty) {
            val request =
                emptyUpdate(endpointId)
                    .copy(
                        baseUrl = baseUrl.trim().takeIf { it != endpoint.baseUrl },
                        apiKey = apiKey.trim().takeIf { it != endpoint.apiKey },
                        apiPath = apiPath.trim().takeIf { it != endpoint.apiPath },
                    )
            try {
                show(api.updateProviderEndpoint(request))
            } catch (e: ServiceException) {
                baseUrlError = fieldText(e.failure, Field.ProviderBaseUrl)
                throw e
            }
        }
        if (apiKey == sent.first) apiKey = endpoint.apiKey
        if (baseUrl == sent.second) baseUrl = endpoint.baseUrl
        if (apiPath == sent.third) apiPath = endpoint.apiPath
    }

    fun changeBaseUrl(value: String) {
        baseUrl = value
        baseUrlError = null
    }

    fun setEnabled(enabled: Boolean) {
        if (enabled && !canEnable) return
        afterDrafts {
            writes.update("enabled", endpointId, { it.copy(enabled = enabled) }) { changed ->
                emptyUpdate(changed.id).copy(enabled = changed.enabled)
            }
        }
    }

    /** Offers the formats the provider lacks once every edit is stored. */
    fun offerFormats() {
        viewModelScope.launch {
            if (autoSave.flush()) formats.open(provider, endpoint.baseUrl)
        }
    }

    /** Restores the preset settings, giving up every edit that is not stored. */
    fun reset() =
        commitWithoutDrafts("reset") {
            show(api.resetProvider(provider.id))
            check.clear()
            showStored()
        }

    /** Removes the endpoint, giving up every edit that is not stored. */
    fun removeFormat() =
        commitWithoutDrafts("remove") {
            onChange(api.removeProviderEndpoint(endpointId))
        }

    /** Deletes the provider, giving up every edit that is not stored. */
    fun delete() =
        commitWithoutDrafts("delete") {
            api.deleteProvider(provider.id)
            onDelete(provider.id)
        }

    fun addModel(model: String) {
        val id = model.trim()
        if (id.isNotEmpty() && endpoint.models.none { it.id == id }) {
            addNewModels(listOf(id)) { current, added -> added + current }
        }
    }

    fun removeModel(model: String) {
        saveModels("remove:$model") { current -> current.filterNot { it.id == model } }
    }

    fun setModelEnabled(model: String, enabled: Boolean) {
        saveModels("enabled:$model") { current ->
            current.map { if (it.id == model) it.copy(enabled = enabled) else it }
        }
    }

    /** Saves [updated] in place of the existing model with the same ID. */
    fun updateModel(updated: Model) {
        saveModels("edit:${updated.id}") { current ->
            current.map { if (it.id == updated.id) updated else it }
        }
    }

    /** Fetches the models upstream lists for the connection, saving a typed one first. */
    fun fetchModels() {
        if (fetchState is ModelFetchState.Fetching) return
        fetchState = ModelFetchState.Fetching
        viewModelScope.launch {
            fetchState =
                try {
                    if (writes.storeDrafts()) ModelFetchState.Picking(api.fetchModels(endpointId))
                    else ModelFetchState.Idle
                } catch (e: ServiceException) {
                    ModelFetchState.Failed(failureNotice(e.failure))
                }
        }
    }

    fun addFetched(picked: List<String>) {
        fetchState = ModelFetchState.Idle
        addModelError = null
        val ids = picked.filterNot { id -> endpoint.models.any { it.id == id } }
        if (ids.isNotEmpty()) addNewModels(ids) { current, added -> current + added }
    }

    fun dismissFetched() {
        if (fetchState is ModelFetchState.Picking) fetchState = ModelFetchState.Idle
    }

    fun check() = check.run()

    /**
     * Saves the models the engine builds for [ids] with [place], keeping only those the endpoint
     * still lacks by the time the write runs.
     */
    private fun addNewModels(ids: List<String>, place: (List<Model>, List<Model>) -> List<Model>) {
        addModelError = null
        addingModels = ++pendingAdditions > 0
        viewModelScope.launch {
            try {
                if (writes.storeDrafts()) {
                    val created = api.newModels(endpoint.apiFormat, endpoint.baseUrl, ids)
                    saveModels("add:$ids") { current ->
                        val missing = created.filterNot { model ->
                            current.any { it.id == model.id }
                        }
                        place(current, missing)
                    }
                }
            } catch (e: ServiceException) {
                addModelError = failureNotice(e.failure)
            } finally {
                addingModels = --pendingAdditions > 0
            }
        }
    }

    private fun saveModels(key: String, transform: (List<Model>) -> List<Model>) = afterDrafts {
        writes.updateModels(key, endpointId, { modelSaveFailure = it }, transform)
    }

    /** Runs [action] once the typed connection is stored, and not at all when it is refused. */
    private fun afterDrafts(action: () -> Unit) {
        if (dirty) viewModelScope.launch { if (writes.storeDrafts()) action() } else action()
    }

    private fun commitWithoutDrafts(key: String, change: suspend () -> Unit) {
        autoSave.discard()
        autoSave.queue.commit(key, change)
    }

    private fun dropDrafts() {
        rename.dismiss()
        showStored()
    }

    private fun showStored() {
        apiKey = endpoint.apiKey
        baseUrl = endpoint.baseUrl
        apiPath = endpoint.apiPath
        baseUrlError = null
    }

    private fun show(changed: Provider) {
        provider = changed
        onChange(changed)
    }
}
