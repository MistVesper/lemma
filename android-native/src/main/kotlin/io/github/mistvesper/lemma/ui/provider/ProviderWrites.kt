package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderEndpoint
import io.github.mistvesper.lemma.core.UpdateProviderEndpointRequest
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.ui.components.SaveQueue

private const val CONNECTION = "connection"

/**
 * Saves the changes of one provider through [queue], so each save starts from the [provider] that
 * the saves before it left; [show] presents a changed provider. [saveDrafts] stores the typed
 * connection, which [hasDrafts] tells apart from the stored one.
 */
internal class ProviderWrites(
    private val api: LemmaApi,
    private val queue: SaveQueue,
    private val provider: () -> Provider,
    private val show: (Provider) -> Unit,
    private val hasDrafts: () -> Boolean,
    private val saveDrafts: suspend () -> Unit,
) {
    /** Queues the typed connection, or calls [onUnchanged] when it is the stored one. */
    fun commitDrafts(onUnchanged: () -> Unit) {
        if (hasDrafts() || queue.isBusy) {
            queue.commit(CONNECTION, saveDrafts)
        } else {
            queue.discard(CONNECTION)
            onUnchanged()
        }
    }

    /** Saves the typed connection and returns whether the engine stored it. */
    suspend fun storeDrafts(): Boolean {
        if (!hasDrafts()) return true
        queue.commit(CONNECTION, saveDrafts)
        queue.flush()
        return !queue.hasFailed(CONNECTION)
    }

    /**
     * Queues, as [key] of the endpoint [endpointId], a save that shows that endpoint changed by
     * [change] at once and sends the request [request] builds from it, restoring the provider
     * before the change when the engine refuses it; a [change] that returns null leaves the
     * endpoint as it is and sends nothing.
     */
    fun update(
        key: String,
        endpointId: String,
        change: (ProviderEndpoint) -> ProviderEndpoint?,
        request: (ProviderEndpoint) -> UpdateProviderEndpointRequest,
    ) {
        queue.commit("$key:$endpointId") {
            val previous = provider()
            change(previous.endpoints.first { it.id == endpointId })?.let { changed ->
                show(previous.withEndpoint(changed))
                try {
                    show(api.updateProviderEndpoint(request(changed)))
                } catch (e: ServiceException) {
                    show(previous)
                    throw e
                }
            }
        }
    }

    /** Queues a model list replacement, reporting any save failure to [onFailure]. */
    fun updateModels(
        key: String,
        endpointId: String,
        onFailure: (ClientFailure?) -> Unit,
        transform: (List<Model>) -> List<Model>,
    ) {
        queue.commit("models:$key:$endpointId") {
            val previous = provider()
            val endpoint = previous.endpoints.first { it.id == endpointId }
            val updated = transform(endpoint.models)
            if (updated == endpoint.models) return@commit
            onFailure(null)
            val changed = endpoint.copy(models = updated)
            show(previous.withEndpoint(changed))
            try {
                show(api.updateProviderEndpoint(emptyUpdate(changed.id).copy(models = updated)))
            } catch (e: ServiceException) {
                show(previous)
                onFailure(e.failure)
                throw e
            }
        }
    }
}
