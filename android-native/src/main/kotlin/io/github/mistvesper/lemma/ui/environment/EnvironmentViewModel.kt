package io.github.mistvesper.lemma.ui.environment

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.EnvVar
import io.github.mistvesper.lemma.core.Environment
import io.github.mistvesper.lemma.core.UpdateEnvironmentRequest
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.ui.components.AutoSave
import kotlinx.coroutines.launch

private const val ENVIRONMENT = "environment"

/** Explicit load state of the execution environment screen. */
internal sealed interface EnvironmentState {
    data object Loading : EnvironmentState

    data class Error(val notice: FailureNotice) : EnvironmentState

    /** The form [draft] as edited over [saved], with what the last save reported for its values. */
    data class Ready(val saved: Environment, val draft: EnvironmentDraft) : EnvironmentState
}

/**
 * Edits the environment of the commands the tools run as rows. Every save sends the whole form as
 * it is once the save runs.
 */
internal class EnvironmentViewModel(private val api: LemmaApi) : ViewModel() {
    private var lastRowId = 0

    var state by mutableStateOf<EnvironmentState>(EnvironmentState.Loading)
        private set

    /** Whether a save would change what the engine stores. */
    val dirty: Boolean
        get() =
            when (val current = state) {
                EnvironmentState.Loading,
                is EnvironmentState.Error -> false
                is EnvironmentState.Ready ->
                    settingsOf(current.saved) != current.draft.filled().request()
            }

    val autoSave =
        AutoSave(
            viewModelScope,
            { (state as? EnvironmentState.Ready)?.draft?.request() },
            { dirty },
            ::commit,
            ::showStored,
        )

    init {
        load()
    }

    /** Retries loading the environment after a load failure. */
    fun retry() {
        if (state !is EnvironmentState.Error) return
        load()
    }

    fun selectShell(id: String?) {
        edit { it.copy(shell = id, shellError = null) }
        commit()
    }

    fun addPath() {
        editPaths { it + pathRow("", stored = false) }
    }

    fun changePath(id: Int, path: String) = editPaths { rows ->
        rows.map { if (it.id == id) it.copy(path = path, error = null) else it }
    }

    fun removePath(id: Int) {
        editPaths { rows -> rows.filterNot { it.id == id } }
        commit()
    }

    fun addVariable() {
        editVariables { it + variableRow(EnvVar(key = "", value = ""), stored = false) }
    }

    fun changeVariableKey(id: Int, key: String) = editVariables { rows ->
        rows.map { if (it.id == id) it.copy(key = key, keyError = null) else it }
    }

    fun changeVariableValue(id: Int, value: String) = editVariables { rows ->
        rows.map { if (it.id == id) it.copy(value = value, valueError = null) else it }
    }

    fun removeVariable(id: Int) {
        editVariables { rows -> rows.filterNot { it.id == id } }
        commit()
    }

    private fun commit() {
        if (dirty || autoSave.queue.isBusy) {
            autoSave.queue.commit(ENVIRONMENT, ::save)
        } else {
            autoSave.queue.discard(ENVIRONMENT)
        }
    }

    private suspend fun save() {
        val ready = state as? EnvironmentState.Ready ?: return
        if (!dirty) return
        val sent = ready.draft.filled()
        val (shell, extraPath, variables) = sent.request()
        try {
            val stored = api.updateEnvironment(shell, extraPath, variables)
            updateReady { it.copy(saved = stored, draft = it.draft.withStored(sent, stored)) }
        } catch (e: ServiceException) {
            edit { it.withViolations(sent, e.failure) }
            throw e
        }
    }

    private fun load() {
        state = EnvironmentState.Loading
        viewModelScope.launch {
            state =
                try {
                    val loaded = api.getEnvironment()
                    EnvironmentState.Ready(loaded, draftOf(loaded))
                } catch (e: ServiceException) {
                    EnvironmentState.Error(failureNotice(e.failure))
                }
        }
    }

    private fun showStored() = updateReady { it.copy(draft = draftOf(it.saved)) }

    private fun editPaths(change: (List<PathRow>) -> List<PathRow>) = edit {
        it.copy(paths = change(it.paths))
    }

    private fun editVariables(change: (List<VariableRow>) -> List<VariableRow>) = edit {
        it.copy(variables = change(it.variables))
    }

    private fun edit(change: (EnvironmentDraft) -> EnvironmentDraft) = updateReady {
        it.copy(draft = change(it.draft))
    }

    private fun updateReady(change: (EnvironmentState.Ready) -> EnvironmentState.Ready) {
        val ready = state as? EnvironmentState.Ready ?: return
        state = change(ready)
    }

    private fun draftOf(environment: Environment) =
        EnvironmentDraft(
            shell = environment.shell,
            shellError = null,
            paths = environment.extraPath.map { pathRow(it, stored = true) },
            variables = environment.variables.map { variableRow(it, stored = true) },
        )

    private fun settingsOf(environment: Environment) =
        UpdateEnvironmentRequest(
            shell = environment.shell,
            extraPath = environment.extraPath,
            variables = environment.variables,
        )

    private fun pathRow(path: String, stored: Boolean) =
        PathRow(id = ++lastRowId, stored = stored, path = path, error = null)

    private fun variableRow(variable: EnvVar, stored: Boolean) =
        VariableRow(
            id = ++lastRowId,
            stored = stored,
            key = variable.key,
            value = variable.value,
            keyError = null,
            valueError = null,
        )
}
