package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.errorText
import kotlinx.coroutines.launch

/** Explicit load state of the AI provider list. */
internal sealed interface ProviderListState {
    data object Loading : ProviderListState

    data class Error(val error: UiText) : ProviderListState

    data class Ready(val providers: List<Provider>) : ProviderListState
}

/**
 * Loads providers for the AI provider pages, which report every provider they store or delete
 * through [store] and [remove].
 */
internal class ProviderViewModel(private val api: LemmaApi) : ViewModel() {

    var state by mutableStateOf<ProviderListState>(ProviderListState.Loading)
        private set

    var query by mutableStateOf("")

    val providers: List<Provider>
        get() =
            when (val current = state) {
                is ProviderListState.Ready -> current.providers
                else -> emptyList()
            }

    /** The providers whose name contains [query], ignoring case. */
    val matches: List<Provider>
        get() = providers.filter { it.name.contains(query.trim(), ignoreCase = true) }

    init {
        load()
    }

    /** Retries loading providers after a load failure. */
    fun retry() {
        if (state !is ProviderListState.Error) return
        load()
    }

    fun provider(id: String): Provider? = providers.find { it.id == id }

    /** Replaces the provider with the ID of [provider], or appends [provider] when it is new. */
    fun store(provider: Provider) {
        val current = state
        if (current !is ProviderListState.Ready) return
        val next =
            if (current.providers.any { it.id == provider.id }) {
                current.providers.map { if (it.id == provider.id) provider else it }
            } else {
                current.providers + provider
            }
        state = ProviderListState.Ready(next)
    }

    fun remove(id: String) {
        val current = state
        if (current !is ProviderListState.Ready) return
        state = ProviderListState.Ready(current.providers.filterNot { it.id == id })
    }

    private fun load() {
        state = ProviderListState.Loading
        viewModelScope.launch {
            state =
                try {
                    ProviderListState.Ready(api.listProviders().providersList)
                } catch (e: ServiceException) {
                    ProviderListState.Error(errorText(e.failure))
                }
        }
    }
}
