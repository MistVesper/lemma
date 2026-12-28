package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.UpdateProviderRequest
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
     * Queues, as [key], a save that shows the provider changed by [change] at once and sends the
     * request [request] builds from it, restoring the provider before the change when the engine
     * refuses it; a [change] that returns null leaves the provider as it is and sends nothing.
     */
    fun update(
        key: String,
        change: (Provider) -> Provider?,
        request: (Provider) -> UpdateProviderRequest,
    ) {
        queue.commit(key) {
            val previous = provider()
            change(previous)?.let { changed ->
                show(changed)
                try {
                    show(api.updateProvider(request(changed)))
                } catch (e: ServiceException) {
                    show(previous)
                    throw e
                }
            }
        }
    }

    /**
     * Switches the provider to [apiFormat], then shows it with the endpoint and models stored for
     * that format and calls [onSwitched]; does nothing when the format is already active.
     */
    fun switchFormat(apiFormat: ApiFormat, onSwitched: () -> Unit) {
        queue.commit("format") {
            val current = provider()
            if (current.apiFormat != apiFormat) {
                show(api.updateProvider(emptyUpdate(current.id).copy(apiFormat = apiFormat)))
                onSwitched()
            }
        }
    }
}
