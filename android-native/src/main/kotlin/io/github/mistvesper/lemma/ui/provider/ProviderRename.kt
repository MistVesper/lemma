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

/**
 * The dialog that renames [provider], saving through [queue]. A blank name restores the preset name
 * of a built-in provider, or the ID of a custom one.
 */
internal class ProviderRename(
    private val api: LemmaApi,
    private val queue: SaveQueue,
    private val provider: () -> Provider,
    private val show: (Provider) -> Unit,
) {
    /** The typed name; null while the dialog is closed. */
    var draft by mutableStateOf<String?>(null)

    var saving by mutableStateOf(false)
        private set

    var error by mutableStateOf<FailureNotice?>(null)
        private set

    val changed: Boolean
        get() = newName()?.let { it != provider().name } ?: false

    fun open() {
        draft = provider().name
        error = null
    }

    /** Closes the dialog, giving up a name the engine refused. */
    fun close() {
        draft = null
        saving = false
        queue.discard(NAME)
    }

    fun save() {
        val name = newName() ?: return
        saving = true
        error = null
        queue.commit(NAME) {
            try {
                show(api.updateProvider(UpdateProviderRequest(provider().id, name)))
                draft = null
            } catch (e: ServiceException) {
                error = failureNotice(e.failure)
                throw e
            } finally {
                saving = false
            }
        }
    }

    private fun newName(): String? {
        val name = draft?.trim() ?: return null
        return if (name.isEmpty() && !provider().builtin) provider().id else name
    }
}
