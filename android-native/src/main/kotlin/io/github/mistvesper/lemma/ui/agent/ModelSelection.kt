package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.surface.ModelChoice
import io.github.mistvesper.lemma.uniffi.pickModel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * The providers and the model the next turn runs on, where [lastModel] is that of the latest reply
 * of the open session; [onFailure] receives why loaded providers could not be read again.
 */
internal class ModelSelection(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val settings: SettingsRepository,
    private val lastModel: () -> ModelChoice?,
    private val onFailure: (ClientFailure) -> Unit,
) {
    private var loading = false

    /** The model picked for the open session, until another one opens. */
    private var picked by mutableStateOf<ModelChoice?>(null)

    var providersState by mutableStateOf<ProvidersState>(ProvidersState.Loading)
        private set

    /** Every provider; empty until they are loaded. */
    val providers: List<Provider>
        get() = (providersState as? ProvidersState.Ready)?.providers.orEmpty()

    /**
     * The model of the next turn: the picked one, else that of the latest reply, else the saved
     * one, else the first one offered; null when no endpoint offers any.
     */
    val current: ModelChoice? by derivedStateOf {
        pickModel(providers, picked ?: lastModel(), settings.getModelChoice())
    }

    /** Reads the providers unless a read is running; a failure keeps the ones read before. */
    fun load() {
        if (loading) return
        loading = true
        scope.launch {
            try {
                providersState = ProvidersState.Ready(api.listProviders().providers)
            } catch (e: ServiceException) {
                if (providersState is ProvidersState.Ready) onFailure(e.failure)
                else providersState = ProvidersState.Failed(failureNotice(e.failure))
            } finally {
                loading = false
            }
        }
    }

    /** Reads the providers again after [ProvidersState.Failed]; does nothing in other states. */
    fun retry() {
        if (providersState !is ProvidersState.Failed) return
        providersState = ProvidersState.Loading
        load()
    }

    /** Selects [choice] for the open session and as the saved one. */
    fun pick(choice: ModelChoice) {
        settings.setModelChoice(choice)
        picked = choice
    }

    /** Forgets the model picked for the session that is left. */
    fun resetPick() {
        picked = null
    }
}
