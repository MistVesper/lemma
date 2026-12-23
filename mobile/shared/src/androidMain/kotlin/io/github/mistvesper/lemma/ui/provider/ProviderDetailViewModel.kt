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
import io.github.mistvesper.lemma.core.UpdateProviderRequest
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.fieldText
import io.github.mistvesper.lemma.i18n.otherText
import kotlinx.coroutines.launch

private val INLINE_FIELDS = setOf(Field.ProviderBaseUrl)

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
    private val writes = ProviderWrites(api, viewModelScope, { provider }, ::show) { error = it }

    var provider by mutableStateOf(initial)
        private set

    var apiKey: String by mutableStateOf(provider.apiKey)
    var baseUrl: String by mutableStateOf(provider.baseUrl)
    var apiPath: String by mutableStateOf(provider.apiPath)

    var saving by mutableStateOf(false)
        private set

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

    val dirty: Boolean
        get() =
            apiKey.trim() != provider.apiKey ||
                baseUrl.trim() != provider.baseUrl ||
                apiPath.trim() != provider.apiPath

    val nameChanged: Boolean
        get() = draftName()?.let { it != provider.name } ?: false

    private val check =
        ProviderCheck(api, viewModelScope, { provider }, { pickedCheckModel }, { !dirty }) {
            listOf(!dirty, provider.apiKey, provider.baseUrl, provider.apiPath).joinToString("\n")
        }

    val checkModel: String?
        get() = check.model

    val checkResult: CheckResult?
        get() = check.result

    fun save() {
        if (!dirty || saving) return
        saving = true
        clearFailure()
        val trimmedKey = apiKey.trim()
        val trimmedUrl = baseUrl.trim()
        val trimmedPath = apiPath.trim()
        writes.launch {
            try {
                val request =
                    UpdateProviderRequest(
                        id = provider.id,
                        name = null,
                        baseUrl = trimmedUrl.takeIf { it != provider.baseUrl },
                        apiKey = trimmedKey.takeIf { it != provider.apiKey },
                        enabled = null,
                        apiPath = trimmedPath.takeIf { it != provider.apiPath },
                        modelsPath = null,
                        models = null,
                    )
                show(api.updateProvider(request))
                check.clear()
                discardEdits()
            } catch (e: ServiceException) {
                val failure = e.failure
                baseUrlError = fieldText(failure, Field.ProviderBaseUrl)
                error = otherText(failure, INLINE_FIELDS)?.let { FailureNotice(it, failure.detail) }
            } finally {
                saving = false
            }
        }
    }

    fun discardEdits() {
        apiKey = provider.apiKey
        baseUrl = provider.baseUrl
        apiPath = provider.apiPath
        clearFailure()
    }

    fun setEnabled(enabled: Boolean) {
        clearFailure()
        writes.update({ it.copy(enabled = enabled) }) { changed ->
            UpdateProviderRequest(
                id = changed.id,
                name = null,
                baseUrl = null,
                apiKey = null,
                enabled = changed.enabled,
                apiPath = null,
                modelsPath = null,
                models = null,
            )
        }
    }

    fun openSettings() {
        nameDraft = provider.name
        nameError = null
    }

    fun closeSettings() {
        nameDraft = null
    }

    fun saveName() {
        val name = draftName() ?: return
        renaming = true
        nameError = null
        writes.launch {
            try {
                val saved =
                    api.updateProvider(
                        UpdateProviderRequest(
                            id = provider.id,
                            name = name,
                            baseUrl = null,
                            apiKey = null,
                            enabled = null,
                            apiPath = null,
                            modelsPath = null,
                            models = null,
                        )
                    )
                show(saved)
                nameDraft = null
            } catch (e: ServiceException) {
                nameError = failureNotice(e.failure)
            } finally {
                renaming = false
            }
        }
    }

    fun delete() {
        clearFailure()
        writes.launch {
            try {
                api.deleteProvider(provider.id)
                onDelete(provider.id)
            } catch (e: ServiceException) {
                error = failureNotice(e.failure)
            }
        }
    }

    fun addModel(model: String) {
        val id = model.trim()
        if (id.isNotEmpty() && provider.models.none { it.id == id }) {
            clearFailure()
            addNewModels(listOf(id)) { current, added -> added + current }
        }
    }

    fun removeModel(model: String) {
        setModels { current -> current.filterNot { it.id == model } }
    }

    fun setToolCalling(model: String, toolCalling: Boolean) {
        setModels { current ->
            current.map {
                if (it.id == model)
                    it.copy(capabilities = it.capabilities.copy(tools = toolCalling))
                else it
            }
        }
    }

    fun fetchModels() {
        if (dirty || fetching) return
        fetching = true
        clearFailure()
        viewModelScope.launch {
            try {
                fetched = api.fetchModels(provider.id)
            } catch (e: ServiceException) {
                error = failureNotice(e.failure)
            } finally {
                fetching = false
            }
        }
    }

    fun addFetched(picked: List<String>) {
        fetched = null
        clearFailure()
        val ids = picked.filterNot { id -> provider.models.any { it.id == id } }
        if (ids.isNotEmpty()) {
            addNewModels(ids) { current, added -> current + added }
        }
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
        viewModelScope.launch {
            val created =
                try {
                    api.newModels(provider.apiFormat, baseUrl.trim(), ids)
                } catch (e: ServiceException) {
                    error = failureNotice(e.failure)
                    return@launch
                }
            saveModels { current ->
                place(current, created.filterNot { model -> current.any { it.id == model.id } })
            }
        }
    }

    private fun setModels(transform: (List<Model>) -> List<Model>) {
        clearFailure()
        saveModels(transform)
    }

    private fun saveModels(transform: (List<Model>) -> List<Model>) {
        writes.update({ previous ->
            val updated = transform(previous.models)
            if (updated == previous.models) {
                null
            } else {
                previous.copy(models = updated)
            }
        }) { changed ->
            UpdateProviderRequest(
                id = changed.id,
                name = null,
                baseUrl = null,
                apiKey = null,
                enabled = null,
                apiPath = null,
                modelsPath = null,
                models = changed.models,
            )
        }
    }

    private fun show(changed: Provider) {
        provider = changed
        onChange(changed)
    }

    /** Clears what the last failed write reported, inline under the base URL and at the form. */
    private fun clearFailure() {
        error = null
        baseUrlError = null
    }

    private fun draftName(): String? = nameDraft?.let { it.trim().ifEmpty { provider.identifier } }
}
