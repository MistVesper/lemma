package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice

/** Edits the API key, enabled flag, and API format of one predefined provider. */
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
                show(api.updateProvider(emptyUpdate(provider.id).copy(apiKey = trimmed)))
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
            emptyUpdate(changed.id).copy(enabled = changed.enabled)
        }
    }

    /** Switches to [apiFormat], dropping an unsaved API key edit. */
    fun switchFormat(apiFormat: ApiFormat) {
        error = null
        writes.switchFormat(apiFormat) {
            check.clear()
            discardEdits()
        }
    }

    fun check() = check.run()

    private fun show(changed: Provider) {
        provider = changed
        onChange(changed)
    }
}
