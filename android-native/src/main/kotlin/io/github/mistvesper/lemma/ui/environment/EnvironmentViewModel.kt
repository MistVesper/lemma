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
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.UpdateEnvironmentRequest
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.fieldText
import io.github.mistvesper.lemma.i18n.otherNotice
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlinx.coroutines.launch

/** Explicit load state of the execution environment screen. */
internal sealed interface EnvironmentState {
    data object Loading : EnvironmentState

    data class Error(val notice: FailureNotice) : EnvironmentState

    data class Ready(val saved: Environment) : EnvironmentState
}

/** Edits the environment of the commands the tools run as rows, saved all at once. */
internal class EnvironmentViewModel(private val api: LemmaApi) : ViewModel() {
    private var lastRowId = 0

    var state by mutableStateOf<EnvironmentState>(EnvironmentState.Loading)
        private set

    /** Id of the chosen shell; null lets the engine pick one. */
    var shell by mutableStateOf<String?>(null)
        private set

    /** What the last save reported for the shell. */
    var shellError by mutableStateOf<UiText?>(null)
        private set

    var paths by mutableStateOf<List<PathRow>>(emptyList())
        private set

    var variables by mutableStateOf<List<VariableRow>>(emptyList())
        private set

    var saving by mutableStateOf(false)
        private set

    /** Whether the last save succeeded and the user has not been told yet. */
    var justSaved by mutableStateOf(false)
        private set

    /** What the last save reported apart from the violations its rows show. */
    var actionError by mutableStateOf<FailureNotice?>(null)
        private set

    val dirty: Boolean
        get() = (state as? EnvironmentState.Ready)?.let { settingsOf(it.saved) != draft() } == true

    init {
        load()
    }

    /** Retries loading the environment after a load failure. */
    fun retry() {
        if (state !is EnvironmentState.Error) return
        load()
    }

    fun selectShell(id: String?) {
        shell = id
        shellError = null
    }

    fun addPath() {
        paths = paths + pathRow("")
    }

    fun changePath(id: Int, path: String) {
        paths = paths.map { if (it.id == id) it.copy(path = path, error = null) else it }
    }

    fun removePath(id: Int) {
        paths = paths.filterNot { it.id == id }
    }

    fun addVariable() {
        variables = variables + variableRow(EnvVar(key = "", value = ""))
    }

    fun changeVariableKey(id: Int, key: String) {
        variables = variables.map { if (it.id == id) it.copy(key = key, keyError = null) else it }
    }

    fun changeVariableValue(id: Int, value: String) {
        variables = variables.map {
            if (it.id == id) it.copy(value = value, valueError = null) else it
        }
    }

    fun removeVariable(id: Int) {
        variables = variables.filterNot { it.id == id }
    }

    fun save() {
        if (!dirty || saving) return
        saving = true
        justSaved = false
        actionError = null
        val (shell, extraPath, variables) = draft()
        viewModelScope.launch {
            try {
                show(api.updateEnvironment(shell, extraPath, variables))
                justSaved = true
            } catch (e: ServiceException) {
                showViolations(e.failure)
            } finally {
                saving = false
            }
        }
    }

    fun discardEdits() {
        val ready = state as? EnvironmentState.Ready ?: return
        actionError = null
        show(ready.saved)
    }

    fun dismissSaved() {
        justSaved = false
    }

    private fun load() {
        state = EnvironmentState.Loading
        viewModelScope.launch {
            try {
                show(api.getEnvironment())
            } catch (e: ServiceException) {
                state = EnvironmentState.Error(failureNotice(e.failure))
            }
        }
    }

    private fun show(environment: Environment) {
        selectShell(environment.shell)
        paths = environment.extraPath.map(::pathRow)
        variables = environment.variables.map(::variableRow)
        state = EnvironmentState.Ready(environment)
    }

    /**
     * Shows each violation of [failure] at the shell or at the row it names by its position, and
     * the rest apart.
     */
    private fun showViolations(failure: ClientFailure) {
        val shownFields =
            listOf(Field.EnvironmentShell) +
                paths.indices.map { Field.EnvironmentPath(it) } +
                variables.indices.flatMap {
                    listOf(Field.EnvironmentVariableKey(it), Field.EnvironmentVariableValue(it))
                }
        shellError = fieldText(failure, Field.EnvironmentShell)
        paths = paths.mapIndexed { index, row ->
            row.copy(error = fieldText(failure, Field.EnvironmentPath(index)))
        }
        variables = variables.mapIndexed { index, row ->
            row.copy(
                keyError = fieldText(failure, Field.EnvironmentVariableKey(index)),
                valueError = fieldText(failure, Field.EnvironmentVariableValue(index)),
            )
        }
        actionError = otherNotice(failure, shownFields.toSet())
    }

    private fun settingsOf(environment: Environment) =
        UpdateEnvironmentRequest(
            shell = environment.shell,
            extraPath = environment.extraPath,
            variables = environment.variables,
        )

    private fun draft() =
        UpdateEnvironmentRequest(
            shell = shell,
            extraPath = paths.map { it.path },
            variables = variables.map { EnvVar(key = it.key, value = it.value) },
        )

    private fun pathRow(path: String) = PathRow(id = ++lastRowId, path = path, error = null)

    private fun variableRow(variable: EnvVar) =
        VariableRow(
            id = ++lastRowId,
            key = variable.key,
            value = variable.value,
            keyError = null,
            valueError = null,
        )
}
