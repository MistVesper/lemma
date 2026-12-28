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

    var apiKey: String by mutableStateOf(provider.apiKey)
    var baseUrl: String by mutableStateOf(provider.baseUrl)
        private set

    var apiPath: String by mutableStateOf(provider.apiPath)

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
            apiKey.trim() != provider.apiKey ||
                baseUrl.trim() != provider.baseUrl ||
                apiPath.trim() != provider.apiPath

    val nameChanged: Boolean
        get() = draftName()?.let { it != provider.name } ?: false

    private val check =
        ProviderCheck(
            api,
            viewModelScope,
            { provider },
            { pickedCheckModel },
            writes::storeDrafts,
        ) {
            listOf(!dirty, provider.apiKey, provider.baseUrl, provider.apiPath).joinToString("\n")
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
                emptyUpdate(provider.id)
                    .copy(
                        baseUrl = baseUrl.trim().takeIf { it != provider.baseUrl },
                        apiKey = apiKey.trim().takeIf { it != provider.apiKey },
                        apiPath = apiPath.trim().takeIf { it != provider.apiPath },
                    )
            try {
                show(api.updateProvider(request))
            } catch (e: ServiceException) {
                baseUrlError = fieldText(e.failure, Field.ProviderBaseUrl)
                throw e
            }
            check.clear()
        }
        if (apiKey == sent.first) apiKey = provider.apiKey
        if (baseUrl == sent.second) baseUrl = provider.baseUrl
        if (apiPath == sent.third) apiPath = provider.apiPath
    }

    fun changeBaseUrl(value: String) {
        baseUrl = value
        baseUrlError = null
    }

    fun setEnabled(enabled: Boolean) = afterDrafts {
        writes.update("enabled", { it.copy(enabled = enabled) }) { changed ->
            emptyUpdate(changed.id).copy(enabled = changed.enabled)
        }
    }

    /**
     * Switches to [apiFormat], whose stored endpoint and models take the place of the shown ones.
     */
    fun switchFormat(apiFormat: ApiFormat) = afterDrafts {
        writes.switchFormat(apiFormat) {
            check.clear()
            showStored()
        }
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
                show(api.updateProvider(emptyUpdate(provider.id).copy(name = name)))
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
        if (id.isNotEmpty() && provider.models.none { it.id == id }) {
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
                if (writes.storeDrafts()) fetched = api.fetchModels(provider.id)
            } finally {
                fetching = false
            }
        }
    }

    fun addFetched(picked: List<String>) {
        fetched = null
        error = null
        val ids = picked.filterNot { id -> provider.models.any { it.id == id } }
        if (ids.isNotEmpty()) addNewModels(ids) { current, added -> current + added }
    }

    fun dismissFetched() {
        fetched = null
    }

    fun check() = check.run()

    /**
     * Saves the models the engine builds for [ids] with [place], keeping only those the provider
     * still lacks by the time the write runs.
     */
    private fun addNewModels(ids: List<String>, place: (List<Model>, List<Model>) -> List<Model>) {
        requestModels {
            if (writes.storeDrafts()) {
                val created = api.newModels(provider.apiFormat, provider.baseUrl, ids)
                saveModels("add:$ids") { current ->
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

    private fun saveModels(key: String, transform: (List<Model>) -> List<Model>) = afterDrafts {
        writes.update(
            "models:$key",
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
        apiKey = provider.apiKey
        baseUrl = provider.baseUrl
        apiPath = provider.apiPath
        baseUrlError = null
    }

    private fun show(changed: Provider) {
        provider = changed
        onChange(changed)
    }

    private fun draftName(): String? = nameDraft?.let { it.trim().ifEmpty { provider.identifier } }
}
