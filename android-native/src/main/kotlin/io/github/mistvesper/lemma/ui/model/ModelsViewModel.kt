package io.github.mistvesper.lemma.ui.model

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import kotlinx.coroutines.launch

/** Load state of the Models settings screen. */
internal sealed interface ModelsState {
    data object Loading : ModelsState

    data class Error(val notice: FailureNotice) : ModelsState

    data class Ready(
        val providers: List<Provider>,
        val defaultModel: ModelChoice?,
        val saving: Boolean,
    ) : ModelsState
}

/**
 * Loads providers and the engine-persisted default model for [ModelsScreen], saving default model
 * changes and surfacing failures through [error].
 */
internal class ModelsViewModel(private val api: LemmaApi) : ViewModel() {
    private var loading = false
    private var needsRefresh = false

    var state by mutableStateOf<ModelsState>(ModelsState.Loading)
        private set

    var error by mutableStateOf<FailureNotice?>(null)
        private set

    init {
        load()
    }

    /** Loads providers and the stored default model unless a read is already running. */
    fun load() {
        if (loading) return
        loading = true
        viewModelScope.launch {
            try {
                val reply = api.listProviders()
                val saving = (state as? ModelsState.Ready)?.saving == true
                state = ModelsState.Ready(reply.providers, reply.defaultModel, saving = saving)
            } catch (e: ServiceException) {
                if (state is ModelsState.Ready) error = failureNotice(e.failure)
                else state = ModelsState.Error(failureNotice(e.failure))
            } finally {
                loading = false
            }
        }
    }

    /** Retries loading after [ModelsState.Error]. */
    fun retry() {
        if (state !is ModelsState.Error) return
        state = ModelsState.Loading
        load()
    }

    /** Marks the screen stale when paused so returning from provider settings refreshes it. */
    fun markStale() {
        needsRefresh = true
    }

    /** Reloads providers when returning after a pause. */
    fun refreshIfStale() {
        if (!needsRefresh) return
        needsRefresh = false
        load()
    }

    /** Persists [model] as the engine default, or null to restore automatic selection. */
    fun selectDefault(model: ModelChoice?) {
        val current = state as? ModelsState.Ready ?: return
        if (current.saving) return
        state = current.copy(saving = true)
        viewModelScope.launch {
            try {
                api.setDefaultModel(model)
                val latest = state as? ModelsState.Ready ?: current
                state = latest.copy(defaultModel = model, saving = false)
            } catch (e: ServiceException) {
                error = failureNotice(e.failure)
                val latest = state as? ModelsState.Ready ?: current
                state = latest.copy(saving = false)
            }
        }
    }

    fun dismissError() {
        error = null
    }
}
