package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.ListDirectoriesReply
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private const val KEY_NEW_SESSION_DIRECTORIES = "new_session_directories"

/**
 * The directories the tools of [openSession] work in, or those picked for the session not created
 * yet while none is open, and the place of the engine's host the user picks more from. The picked
 * ones survive process death in [savedState]; [onFailure] receives why a place could not be listed.
 */
internal class SessionDirectories(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val savedState: SavedStateHandle,
    private val openSession: () -> OpenSession?,
    private val onFailure: (ClientFailure) -> Unit,
) {
    private var browsing: Job? = null

    /** The directories picked for the session not created yet. */
    var ofNewSession: List<String> by
        mutableStateOf(savedState.get<List<String>>(KEY_NEW_SESSION_DIRECTORIES).orEmpty())
        private set

    /** The place last listed; null until the first one is. */
    var listing by mutableStateOf<ListDirectoriesReply?>(null)
        private set

    /** The directories in use, empty for a generated workspace; null until the engine told them. */
    val bound: List<String>?
        get() {
            val session = openSession() ?: return ofNewSession
            return session.directories
        }

    /** Lists the directories in [path], or in the start place when null, unless called again. */
    fun browse(path: String?) {
        browsing?.cancel()
        browsing = scope.launch {
            try {
                listing = api.listDirectories(path)
            } catch (e: ServiceException) {
                onFailure(e.failure)
            }
        }
    }

    fun add(path: String) {
        change { (it + path).distinct() }
    }

    fun remove(path: String) {
        change { it - path }
    }

    /** Returns the tools to the generated workspace. */
    fun clear() {
        change { emptyList() }
    }

    /** Forgets the directories picked for a new session once that session is created. */
    fun resetNewSession() {
        storeNewSession(emptyList())
    }

    private fun change(transform: (List<String>) -> List<String>) {
        val session = openSession()
        if (session == null) {
            storeNewSession(transform(ofNewSession))
        } else {
            session.changeDirectories(transform)
        }
    }

    private fun storeNewSession(directories: List<String>) {
        ofNewSession = directories
        savedState[KEY_NEW_SESSION_DIRECTORIES] = ArrayList(directories)
    }
}
