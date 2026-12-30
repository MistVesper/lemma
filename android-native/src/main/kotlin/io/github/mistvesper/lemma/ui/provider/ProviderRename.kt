package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.UpdateProviderRequest
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.ui.components.SaveQueue

private const val NAME = "name"

internal sealed interface ProviderRenameState {
    data object Closed : ProviderRenameState

    /**
     * The dialog with the typed name [draft], which [attemptId] tells from the ones closed before;
     * [error] tells why its last save failed.
     */
    data class Open(
        val attemptId: Long,
        val draft: String,
        val saving: Boolean = false,
        val error: FailureNotice? = null,
    ) : ProviderRenameState
}

/**
 * The dialog that renames [provider], saving through [queue]. A blank name restores the preset name
 * of a built-in provider, or the ID of a custom one. A save that ends after its dialog closed
 * leaves the dialog opened next as it is.
 */
internal class ProviderRename(
    private val api: LemmaApi,
    private val queue: SaveQueue,
    private val provider: () -> Provider,
    private val show: (Provider) -> Unit,
) {
    private var nextAttempt = 0L

    var state by mutableStateOf<ProviderRenameState>(ProviderRenameState.Closed)
        private set

    /** The typed name; null while the dialog is closed. */
    val draft: String?
        get() = (state as? ProviderRenameState.Open)?.draft

    val saving: Boolean
        get() = (state as? ProviderRenameState.Open)?.saving == true

    val error: FailureNotice?
        get() = (state as? ProviderRenameState.Open)?.error

    val changed: Boolean
        get() = newName()?.let { it != provider().name } ?: false

    fun open() {
        state = ProviderRenameState.Open(++nextAttempt, provider().name)
    }

    /** Edits the typed name, which stays as it is while it is being saved. */
    fun change(value: String) {
        val open = state as? ProviderRenameState.Open ?: return
        if (!open.saving) state = open.copy(draft = value)
    }

    /** Closes the dialog, giving up a name the engine refused. */
    fun close() {
        dismiss()
        queue.discard(NAME)
    }

    /** Closes the dialog and leaves the queued saves as they are. */
    fun dismiss() {
        state = ProviderRenameState.Closed
    }

    fun save() {
        val open = state as? ProviderRenameState.Open ?: return
        val name = newName()
        if (open.saving || !changed || name == null) return
        state = open.copy(saving = true, error = null)
        queue.commit(NAME) {
            try {
                show(api.updateProvider(UpdateProviderRequest(provider().id, name)))
                if (openAttempt(open.attemptId) != null) dismiss()
            } catch (e: ServiceException) {
                openAttempt(open.attemptId)?.let { active ->
                    state = active.copy(saving = false, error = failureNotice(e.failure))
                }
                throw e
            }
        }
    }

    private fun openAttempt(attemptId: Long): ProviderRenameState.Open? =
        (state as? ProviderRenameState.Open)?.takeIf { it.attemptId == attemptId }

    private fun newName(): String? {
        val name = draft?.trim() ?: return null
        return if (name.isEmpty() && !provider().builtin) provider().id else name
    }
}
