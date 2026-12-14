package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.updateProviderRequest
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.errorText
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Edits the API key and enabled flag of one predefined provider. */
internal class PredefinedProviderDetailViewModel(
    private val api: LemmaApi,
    initial: Provider,
    private val onChange: (Provider) -> Unit,
) : ViewModel() {
    private val mutationMutex = Mutex()

    var provider by mutableStateOf(initial)
        private set

    var apiKey: String by mutableStateOf(provider.apiKey)

    var saving by mutableStateOf(false)
        private set

    var error by mutableStateOf<UiText?>(null)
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
        viewModelScope.launch {
            try {
                val saved =
                    api.updateProvider(
                        updateProviderRequest {
                            id = provider.id
                            apiKey = trimmed
                        }
                    )
                show(saved)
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
        error = null
    }

    fun setEnabled(enabled: Boolean) {
        if (enabled && !canEnable) return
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

    fun check() = check.run()

    private fun show(changed: Provider) {
        provider = changed
        onChange(changed)
    }
}
