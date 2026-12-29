package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderEndpoint
import io.github.mistvesper.lemma.core.UpdateProviderRequest
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.fieldText
import io.github.mistvesper.lemma.ui.components.AutoSave
import kotlinx.coroutines.launch

private const val NAME = "name"

/**
 * Edits one custom provider directly over core [Provider] and [Model] messages, building the models
 * it adds with the engine.
 */
internal class ProviderDetailViewModel(
    private val api: LemmaApi,
    initial: Provider,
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

    var provider by mutableStateOf(initial)
        private set

    private var apiFormat by mutableStateOf(initial.initialFormat())

    /** The endpoint the page shows and changes. */
    val endpoint: ProviderEndpoint
        get() = provider.endpointFor(apiFormat)

    var apiKey: String by mutableStateOf(endpoint.apiKey)
    var baseUrl: String by mutableStateOf(endpoint.baseUrl)
        private set

    var apiPath: String by mutableStateOf(endpoint.apiPath)

    /** Why the last request for models failed. */
    var error by mutableStateOf<FailureNotice?>(null)
        private set

    /** The violation the last save reported for the base URL; null when it reported none. */
    var baseUrlError by mutableStateOf<UiText?>(null)
        private set

    var nameDraft by mutableStateOf<String?>(null)

    var renaming by mutableStateOf(false)
        private set

    var nameError by mutableStateOf<FailureNotice?>(null)
        private set

    var pickedCheckModel by mutableStateOf<String?>(null)

    var fetching by mutableStateOf(false)
        private set

    var fetched by mutableStateOf<List<String>?>(null)
        private set

    /** Whether the typed connection differs from the stored one. */
    val dirty: Boolean
        get() =
            apiKey.trim() != endpoint.apiKey ||
                baseUrl.trim() != endpoint.baseUrl ||
                apiPath.trim() != endpoint.apiPath

    val nameChanged: Boolean
        get() = draftName()?.let { it != provider.name } ?: false

    private val check =
        ProviderCheck(
            api,
            viewModelScope,
            { endpoint },
            { pickedCheckModel },
            writes::storeDrafts,
        ) {
            listOf(!dirty, endpoint.id, endpoint.apiKey, endpoint.baseUrl, endpoint.apiPath)
                .joinToString("\n")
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
                emptyUpdate(endpoint.id)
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
            check.clear()
        }
        if (apiKey == sent.first) apiKey = endpoint.apiKey
        if (baseUrl == sent.second) baseUrl = endpoint.baseUrl
        if (apiPath == sent.third) apiPath = endpoint.apiPath
    }

    fun changeBaseUrl(value: String) {
        baseUrl = value
        baseUrlError = null
    }

    fun setEnabled(enabled: Boolean) = afterDrafts {
        writes.update("enabled", endpoint.id, { it.copy(enabled = enabled) }) { changed ->
            emptyUpdate(changed.id).copy(enabled = changed.enabled)
        }
    }

    /** Opens the endpoint for [apiFormat], whose settings take the place of the shown ones. */
    fun openEndpoint(apiFormat: ApiFormat) = afterDrafts {
        this.apiFormat = apiFormat
        check.clear()
        showStored()
    }

    fun openSettings() {
        nameDraft = provider.name
        nameError = null
    }

    /** Closes the settings, giving up a name the engine refused. */
    fun closeSettings() {
        nameDraft = null
        renaming = false
        autoSave.queue.discard(NAME)
    }

    fun saveName() {
        val name = draftName() ?: return
        renaming = true
        nameError = null
        autoSave.queue.commit(NAME) {
            try {
                show(api.updateProvider(UpdateProviderRequest(provider.id, name)))
                nameDraft = null
            } catch (e: ServiceException) {
                nameError = failureNotice(e.failure)
                throw e
            } finally {
                renaming = false
            }
        }
    }

    /** Deletes the provider, giving up every edit that is not stored. */
    fun delete() {
        autoSave.discard()
        autoSave.queue.commit("delete") {
            api.deleteProvider(provider.id)
            onDelete(provider.id)
        }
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

    fun setToolCalling(model: String, toolCalling: Boolean) {
        saveModels("tools:$model") { current ->
            current.map {
                if (it.id == model)
                    it.copy(capabilities = it.capabilities.copy(tools = toolCalling))
                else it
            }
        }
    }

    /** Fetches the models upstream lists for the connection, saving a typed one first. */
    fun fetchModels() {
        if (fetching) return
        fetching = true
        requestModels {
            try {
                if (writes.storeDrafts()) {
                    val asked = endpoint.id
                    val remote = api.fetchModels(asked)
                    if (endpoint.id == asked) fetched = remote
                }
            } finally {
                fetching = false
            }
        }
    }

    fun addFetched(picked: List<String>) {
        fetched = null
        error = null
        val ids = picked.filterNot { id -> endpoint.models.any { it.id == id } }
        if (ids.isNotEmpty()) addNewModels(ids) { current, added -> current + added }
    }

    fun dismissFetched() {
        fetched = null
    }

    fun check() = check.run()

    /**
     * Saves the models the engine builds for [ids] with [place], keeping only those the endpoint
     * still lacks by the time the write runs.
     */
    private fun addNewModels(ids: List<String>, place: (List<Model>, List<Model>) -> List<Model>) {
        requestModels {
            if (writes.storeDrafts()) {
                val target = endpoint
                val created = api.newModels(target.apiFormat, target.baseUrl, ids)
                saveModels("add:$ids", target.id) { current ->
                    place(current, created.filterNot { model -> current.any { it.id == model.id } })
                }
            }
        }
    }

    private fun requestModels(request: suspend () -> Unit) {
        error = null
        viewModelScope.launch {
            try {
                request()
            } catch (e: ServiceException) {
                error = failureNotice(e.failure)
            }
        }
    }

    private fun saveModels(
        key: String,
        endpointId: String = endpoint.id,
        transform: (List<Model>) -> List<Model>,
    ) = afterDrafts {
        writes.update(
            "models:$key",
            endpointId,
            { previous ->
                val updated = transform(previous.models)
                if (updated == previous.models) null else previous.copy(models = updated)
            },
        ) { changed ->
            emptyUpdate(changed.id).copy(models = changed.models)
        }
    }

    /** Runs [action] once the typed connection is stored, and not at all when it is refused. */
    private fun afterDrafts(action: () -> Unit) {
        if (dirty) viewModelScope.launch { if (writes.storeDrafts()) action() } else action()
    }

    private fun dropDrafts() {
        nameDraft = null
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

    private fun draftName(): String? = nameDraft?.let { it.trim().ifEmpty { provider.id } }
}
