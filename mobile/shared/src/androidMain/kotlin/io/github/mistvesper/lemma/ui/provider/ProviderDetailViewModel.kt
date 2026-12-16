package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.gen.lemma.v1.Model
import io.github.mistvesper.gen.lemma.v1.ModelTemplate
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.providerModelsPatch
import io.github.mistvesper.gen.lemma.v1.updateProviderRequest
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.newModel
import io.github.mistvesper.lemma.client.withTools
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.errorText
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * Edits one custom provider directly over Protobuf [Provider] and [Model] messages, creating added
 * models from [modelTemplate].
 */
internal class ProviderDetailViewModel(
    private val api: LemmaApi,
    initial: Provider,
    private val modelTemplate: ModelTemplate?,
    private val onChange: (Provider) -> Unit,
    private val onDelete: (String) -> Unit,
) : ViewModel() {
    private val mutationMutex = Mutex()

    var provider by mutableStateOf(initial)
        private set

    var apiKey: String by mutableStateOf(provider.apiKey)
    var baseUrl: String by mutableStateOf(provider.baseUrl)
    var apiPath: String by mutableStateOf(provider.apiPath)

    var saving by mutableStateOf(false)
        private set

    var error by mutableStateOf<UiText?>(null)
        private set

    var nameDraft by mutableStateOf<String?>(null)

    var renaming by mutableStateOf(false)
        private set

    var nameError by mutableStateOf<UiText?>(null)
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

    val baseUrlValid: Boolean
        get() = isBaseUrlValid(baseUrl)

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
        if (!dirty || !baseUrlValid || saving) return
        saving = true
        error = null
        val trimmedKey = apiKey.trim()
        val trimmedUrl = baseUrl.trim()
        val trimmedPath = apiPath.trim()
        viewModelScope.launch {
            try {
                val request = updateProviderRequest {
                    id = provider.id
                    if (trimmedKey != provider.apiKey) apiKey = trimmedKey
                    if (trimmedUrl != provider.baseUrl) baseUrl = trimmedUrl
                    if (trimmedPath != provider.apiPath) apiPath = trimmedPath
                }
                show(api.updateProvider(request))
                check.clear()
                discardEdits()
            } catch (e: ServiceException) {
                error = errorText(e.failure)
            } finally {
                saving = false
            }
        }
    }

    fun discardEdits() {
        apiKey = provider.apiKey
        baseUrl = provider.baseUrl
        apiPath = provider.apiPath
        error = null
    }

    fun setEnabled(enabled: Boolean) {
        error = null
        viewModelScope.launch {
            mutationMutex.withLock {
                val previous = provider
                show(previous.copy { this.enabled = enabled })
                try {
                    val saved =
                        api.updateProvider(
                            updateProviderRequest {
                                id = previous.id
                                this.enabled = enabled
                            }
                        )
                    show(saved)
                } catch (e: ServiceException) {
                    show(previous)
                    error = errorText(e.failure)
                }
            }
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
        viewModelScope.launch {
            try {
                val saved =
                    api.updateProvider(
                        updateProviderRequest {
                            id = provider.id
                            this.name = name
                        }
                    )
                show(saved)
                nameDraft = null
            } catch (e: ServiceException) {
                nameError = errorText(e.failure)
            } finally {
                renaming = false
            }
        }
    }

    fun delete() {
        error = null
        viewModelScope.launch {
            try {
                api.deleteProvider(provider.id)
                onDelete(provider.id)
            } catch (e: ServiceException) {
                error = errorText(e.failure)
            }
        }
    }

    fun addModel(model: String) {
        val id = model.trim()
        if (id.isNotEmpty() && provider.modelsList.none { it.id == id }) {
            setModels { current -> listOf(newModel(id, modelTemplate)) + current }
        }
    }

    fun removeModel(model: String) {
        setModels { current -> current.filterNot { it.id == model } }
    }

    fun setToolCalling(model: String, toolCalling: Boolean) {
        setModels { current ->
            current.map { if (it.id == model) it.withTools(toolCalling) else it }
        }
    }

    fun fetchModels() {
        if (dirty || fetching) return
        fetching = true
        error = null
        viewModelScope.launch {
            try {
                fetched = api.fetchModels(provider.id)
            } catch (e: ServiceException) {
                error = errorText(e.failure)
            } finally {
                fetching = false
            }
        }
    }

    fun addFetched(picked: List<String>) {
        fetched = null
        setModels { current ->
            val added = picked.filterNot { id -> current.any { it.id == id } }
            current + added.map { newModel(it, modelTemplate) }
        }
    }

    fun dismissFetched() {
        fetched = null
    }

    fun check() = check.run()

    private fun setModels(transform: (List<Model>) -> List<Model>) {
        error = null
        viewModelScope.launch {
            mutationMutex.withLock {
                val previous = provider
                val updatedModels = transform(previous.modelsList)
                show(
                    previous.copy {
                        models.clear()
                        models.addAll(updatedModels)
                    }
                )
                try {
                    val saved =
                        api.updateProvider(
                            updateProviderRequest {
                                id = previous.id
                                models = providerModelsPatch { models.addAll(updatedModels) }
                            }
                        )
                    show(saved)
                } catch (e: ServiceException) {
                    show(previous)
                    error = errorText(e.failure)
                }
            }
        }
    }

    private fun show(changed: Provider) {
        provider = changed
        onChange(changed)
    }

    private fun draftName(): String? = nameDraft?.let { it.trim().ifEmpty { provider.identifier } }
}
