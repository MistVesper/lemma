package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.UpdateProviderRequest
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice

/** Edits the API key and enabled flag of one predefined provider. */
internal class PredefinedProviderDetailViewModel(
    private val api: LemmaApi,
    initial: Provider,
    private val onChange: (Provider) -> Unit,
) : ViewModel() {
    private val writes = ProviderWrites(api, viewModelScope, { provider }, ::show) { error = it }

    var provider by mutableStateOf(initial)
        private set

    var apiKey: String by mutableStateOf(provider.apiKey)

    var saving by mutableStateOf(false)
        private set

    var error by mutableStateOf<FailureNotice?>(null)
        private set

    var pickedCheckModel by mutableStateOf<String?>(null)

    val dirty: Boolean
        get() = apiKey.trim() != provider.apiKey

    val canEnable: Boolean
        get() = provider.apiKey.isNotBlank()

    private val check =
        ProviderCheck(api, viewModelScope, { provider }, { pickedCheckModel }, { !dirty }) {
            listOf(!dirty, provider.apiKey, provider.apiFormat).joinToString("\n")
        }

    val checkModel: String?
        get() = check.model

    val checkResult: CheckResult?
        get() = check.result

    fun save() {
        if (!dirty || saving) return
        saving = true
        error = null
        val trimmed = apiKey.trim()
        writes.launch {
            try {
                val saved =
                    api.updateProvider(
                        UpdateProviderRequest(
                            id = provider.id,
                            name = null,
                            baseUrl = null,
                            apiKey = trimmed,
                            enabled = null,
                            apiPath = null,
                            modelsPath = null,
                            models = null,
                        )
                    )
                show(saved)
                check.clear()
                discardEdits()
            } catch (e: ServiceException) {
                error = failureNotice(e.failure)
            } finally {
                saving = false
            }
        }
    }

    fun discardEdits() {
        apiKey = provider.apiKey
        error = null
    }

    fun setEnabled(enabled: Boolean) {
        if (enabled && !canEnable) return
        error = null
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

    fun check() = check.run()

    private fun show(changed: Provider) {
        provider = changed
        onChange(changed)
    }
}
