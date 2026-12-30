package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.ListDirectoriesReply
import io.github.mistvesper.lemma.core.Workspace
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.fieldText
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

private const val KEY_NEW_SESSION_DIRECTORIES = "new_session_directories"

/**
 * The directories the tools of [openSession] work in, or those picked for the session not created
 * yet while none is open, and the workspaces and the place of the engine's host the user picks more
 * from. The picked ones survive process death in [savedState]; [onFailure] receives why a call
 * failed.
 */
internal class SessionDirectories(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val savedState: SavedStateHandle,
    private val openSession: () -> OpenSession?,
    private val onFailure: (ClientFailure) -> Unit,
) {
    private val workspaceCalls = Mutex()
    private var browsing: Job? = null

    /** The directories picked for the session not created yet. */
    var ofNewSession: List<String> by
        mutableStateOf(savedState.get<List<String>>(KEY_NEW_SESSION_DIRECTORIES).orEmpty())
        private set

    /** The workspaces in the order the engine lists them; null until it first did. */
    var workspaces by mutableStateOf<List<Workspace>?>(null)
        private set

    /** The name typed for the workspace to create. */
    var newWorkspaceName by mutableStateOf("")

    /** The violation the last creation reported for the typed name; null when it reported none. */
    var newWorkspaceError by mutableStateOf<UiText?>(null)
        private set

    var creatingWorkspace by mutableStateOf(false)
        private set

    /** The place last listed; null until the first one is. */
    var listing by mutableStateOf<ListDirectoriesReply?>(null)
        private set

    /** The directories in use, which are always known for the session not created yet. */
    val bound: BoundDirectories
        get() = openSession()?.directories ?: BoundDirectories.Known(ofNewSession)

    /** Lists the workspaces and the place last shown, or the start place, again. */
    fun load() {
        scope.launch { workspaceCalls.withLock { listWorkspaces() } }
        browse(listing?.current)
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

    /** Creates the workspace of the typed name and adds it to the directories in use. */
    fun createWorkspace() {
        if (creatingWorkspace) return
        creatingWorkspace = true
        newWorkspaceError = null
        val session = openSession()
        scope.launch {
            try {
                val created = workspaceCalls.withLock {
                    api.createWorkspace(newWorkspaceName).also { listWorkspaces() }
                }
                newWorkspaceName = ""
                change(session) { (it + created.path).distinct() }
            } catch (e: ServiceException) {
                newWorkspaceError = fieldText(e.failure, Field.WorkspaceName)
                if (newWorkspaceError == null) onFailure(e.failure)
            } finally {
                creatingWorkspace = false
            }
        }
    }

    /** Deletes [workspace] and its files, and drops it from the picked directories. */
    fun deleteWorkspace(workspace: Workspace) {
        scope.launch {
            workspaceCalls.withLock {
                try {
                    api.deleteWorkspace(workspace.name)
                    storeNewSession(ofNewSession - workspace.path)
                } catch (e: ServiceException) {
                    onFailure(e.failure)
                }
                listWorkspaces()
            }
        }
    }

    fun add(path: String): DirectoryChangeResult = change(openSession()) { (it + path).distinct() }

    fun remove(path: String): DirectoryChangeResult = change(openSession()) { it - path }

    /** Returns the tools to the scratch directory. */
    fun clear(): DirectoryChangeResult = change(openSession()) { emptyList() }

    /**
     * Forgets the directories picked for a new session once that session is created with
     * [expected], unless others were picked since.
     */
    fun resetNewSessionIfUnchanged(expected: List<String>) {
        if (ofNewSession == expected) storeNewSession(emptyList())
    }

    private suspend fun listWorkspaces() {
        try {
            workspaces = api.listWorkspaces()
        } catch (e: ServiceException) {
            onFailure(e.failure)
        }
    }

    /** Applies [transform] to the directories of [session], or to the picked ones when null. */
    private fun change(
        session: OpenSession?,
        transform: (List<String>) -> List<String>,
    ): DirectoryChangeResult {
        if (session != null) return session.changeDirectories(transform)
        storeNewSession(transform(ofNewSession))
        return DirectoryChangeResult.Queued
    }

    private fun storeNewSession(directories: List<String>) {
        ofNewSession = directories
        savedState[KEY_NEW_SESSION_DIRECTORIES] = ArrayList(directories)
    }
}
