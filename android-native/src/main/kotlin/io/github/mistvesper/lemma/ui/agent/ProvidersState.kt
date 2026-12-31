package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.i18n.FailureNotice

/** Load state of the configured providers for the session stage. */
internal sealed interface ProvidersState {
    data object Loading : ProvidersState

    data class Failed(val notice: FailureNotice) : ProvidersState

    data class Ready(val providers: List<Provider>, val defaultModel: ModelChoice?) : ProvidersState
}

/** Whether the user can pick any model; null until the providers are loaded. */
internal val ProvidersState.offersModel: Boolean?
    get() =
        when (this) {
            ProvidersState.Loading,
            is ProvidersState.Failed -> null
            is ProvidersState.Ready -> providers.any { it.offersModel }
        }
