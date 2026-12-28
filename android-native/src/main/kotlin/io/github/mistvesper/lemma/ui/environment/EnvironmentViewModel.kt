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

    data class Ready(val saved: Environment) : EnvironmentState
}

/**
 * Edits the environment of the commands the tools run as rows. Every save sends the whole form as
 * it is once the save runs.
 */
internal class EnvironmentViewModel(private val api: LemmaApi) : ViewModel() {
    private var lastRowId = 0

    var state by mutableStateOf<EnvironmentState>(EnvironmentState.Loading)
        private set

    /** The form as edited, with what the last save reported for its values. */
    var draft by mutableStateOf(EnvironmentDraft(null, null, emptyList(), emptyList()))
        private set

    /** Whether a save would change what the engine stores. */
    val dirty: Boolean
        get() =
            (state as? EnvironmentState.Ready)?.let {
                settingsOf(it.saved) != draft.filled().request()
            } == true

    val autoSave = AutoSave(viewModelScope, { draft.request() }, { dirty }, ::commit, ::showStored)

    init {
        load()
    }

    /** Retries loading the environment after a load failure. */
    fun retry() {
        if (state !is EnvironmentState.Error) return
        load()
    }

    fun selectShell(id: String?) {
        draft = draft.copy(shell = id, shellError = null)
        commit()
    }

    fun addPath() {
        draft = draft.copy(paths = draft.paths + pathRow("", stored = false))
    }

    fun changePath(id: Int, path: String) = editPaths { rows ->
        rows.map { if (it.id == id) it.copy(path = path, error = null) else it }
    }

    fun removePath(id: Int) {
        editPaths { rows -> rows.filterNot { it.id == id } }
        commit()
    }

    fun addVariable() {
        val row = variableRow(EnvVar(key = "", value = ""), stored = false)
        draft = draft.copy(variables = draft.variables + row)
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
        if (!dirty) return
        val sent = draft.filled()
        val (shell, extraPath, variables) = sent.request()
        try {
            val stored = api.updateEnvironment(shell, extraPath, variables)
            draft = draft.withStored(sent, stored)
            state = EnvironmentState.Ready(stored)
        } catch (e: ServiceException) {
            draft = draft.withViolations(sent, e.failure)
            throw e
        }
    }

    private fun load() {
        state = EnvironmentState.Loading
        viewModelScope.launch {
            try {
                state = EnvironmentState.Ready(api.getEnvironment())
                showStored()
            } catch (e: ServiceException) {
                state = EnvironmentState.Error(failureNotice(e.failure))
            }
        }
    }

    private fun showStored() {
        val saved = (state as? EnvironmentState.Ready)?.saved ?: return
        draft =
            EnvironmentDraft(
                shell = saved.shell,
                shellError = null,
                paths = saved.extraPath.map { pathRow(it, stored = true) },
                variables = saved.variables.map { variableRow(it, stored = true) },
            )
    }

    private fun editPaths(edit: (List<PathRow>) -> List<PathRow>) {
        draft = draft.copy(paths = edit(draft.paths))
    }

    private fun editVariables(edit: (List<VariableRow>) -> List<VariableRow>) {
        draft = draft.copy(variables = edit(draft.variables))
    }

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
