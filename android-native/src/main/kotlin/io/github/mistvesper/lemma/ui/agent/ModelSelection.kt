package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.uniffi.pickModel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * The providers and the model the next turn runs on, where [storedModel] is the one stored for the
 * active session and [lastModel] that of the latest reply of the open session; [onFailure] receives
 * why loaded providers could not be read again.
 */
internal class ModelSelection(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val isOpenSession: () -> Boolean,
    private val storedModel: () -> ModelChoice?,
    private val lastModel: () -> ModelChoice?,
    private val onFailure: (ClientFailure) -> Unit,
) {
    private var loading = false

    /** The model carried from an open session on explicit New Session navigation. */
    private var carriedModel by mutableStateOf<ModelChoice?>(null)

    var providersState by mutableStateOf<ProvidersState>(ProvidersState.Loading)
        private set

    /** Every provider; empty until they are loaded. */
    val providers: List<Provider>
        get() = (providersState as? ProvidersState.Ready)?.providers.orEmpty()

    /** The engine-persisted default model; null when automatic or not yet loaded. */
    val defaultModel: ModelChoice?
        get() = (providersState as? ProvidersState.Ready)?.defaultModel

    /**
     * The model of the next turn: the stored one, else that of the latest reply on an open session
     * or the carried one on New Session, else the engine default model, else the first one offered;
     * null when no endpoint offers any.
     */
    val current: ModelChoice? by derivedStateOf {
        val preferred = storedModel() ?: if (isOpenSession()) lastModel() else carriedModel
        pickModel(providers, preferred, defaultModel)
    }

    /** Reads the providers unless a read is running; a failure keeps the ones read before. */
    fun load() {
        if (loading) return
        loading = true
        scope.launch {
            try {
                val reply = api.listProviders()
                providersState = ProvidersState.Ready(reply.providers, reply.defaultModel)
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

    /** Carries [choice] from a left open session into New Session without overriding a draft. */
    fun carry(choice: ModelChoice) {
        carriedModel = choice
    }

    /** Clears the carried model once another one is selected or its New Session is left. */
    fun clearCarried() {
        carriedModel = null
    }
}
