package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.UpdateProviderRequest
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * Runs the writes of one provider one at a time, so each write starts from the [provider] that the
 * writes before it left; [show] presents a changed provider and [onFailure] a failed update.
 */
internal class ProviderWrites(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val provider: () -> Provider,
    private val show: (Provider) -> Unit,
    private val onFailure: (FailureNotice) -> Unit,
) {
    private val mutex = Mutex()

    /** Runs [write] once the writes launched before it finish. */
    fun launch(write: suspend () -> Unit) {
        scope.launch { mutex.withLock { write() } }
    }

    /**
     * Shows the provider changed by [change] at once and saves it with the request [request] builds
     * from it, restoring the provider before the change when the update fails; a [change] that
     * returns null leaves the provider as it is and saves nothing.
     */
    fun update(change: (Provider) -> Provider?, request: (Provider) -> UpdateProviderRequest) =
        launch {
            val previous = provider()
            val changed = change(previous) ?: return@launch
            show(changed)
            try {
                show(api.updateProvider(request(changed)))
            } catch (e: ServiceException) {
                show(previous)
                onFailure(failureNotice(e.failure))
            }
        }
}
