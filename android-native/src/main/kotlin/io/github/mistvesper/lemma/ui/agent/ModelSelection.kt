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
 * The providers and the model the next turn runs on, where [lastModel] is that of the latest reply
 * of the open session; [onFailure] receives why loaded providers could not be read again.
 */
internal class ModelSelection(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val isOpenSession: () -> Boolean,
    private val lastModel: () -> ModelChoice?,
    private val onFailure: (ClientFailure) -> Unit,
) {
    private var loading = false

    /** The model picked for the open session, until another one opens. */
    private var openSessionPicked by mutableStateOf<ModelChoice?>(null)

    /** The model explicitly picked on the New Session draft stage. */
    private var newSessionPicked by mutableStateOf<ModelChoice?>(null)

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
     * The model of the next turn: session pick or latest reply on an open session, else draft pick
     * or carried model on New Session, else the engine default model, else the first one offered;
     * null when no endpoint offers any.
     */
    val current: ModelChoice? by derivedStateOf {
        val preferred =
            if (isOpenSession()) openSessionPicked ?: lastModel()
            else newSessionPicked ?: carriedModel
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

    /** Selects [choice] for the open session or the New Session draft without altering defaults. */
    fun pick(choice: ModelChoice) {
        if (isOpenSession()) {
            openSessionPicked = choice
        } else {
            newSessionPicked = choice
            carriedModel = null
        }
    }

    /** Carries [choice] from a left open session into New Session without overriding a draft. */
    fun carry(choice: ModelChoice) {
        carriedModel = choice
    }

    /** Clears any carried model when opening a session or closing a deleted session. */
    fun clearCarried() {
        carriedModel = null
    }

    /** Forgets the model picked for the open session that is left. */
    fun resetOpenPick() {
        openSessionPicked = null
    }

    /** Captures the New Session draft pick at creation submit time. */
    fun snapshotNewSession(): ModelChoice? = newSessionPicked

    /** Clears the New Session draft and carried models unless a new pick occurred in flight. */
    fun clearNewSessionIfUnchanged(submitted: ModelChoice?) {
        if (newSessionPicked == submitted) {
            newSessionPicked = null
            carriedModel = null
        }
    }
}
