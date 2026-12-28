package io.github.mistvesper.lemma.ui.environment

import io.github.mistvesper.lemma.core.EnvVar
import io.github.mistvesper.lemma.core.Environment
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.UpdateEnvironmentRequest
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.fieldText
import io.github.mistvesper.lemma.surface.ClientFailure

/** The content of the environment form; a null [shell] lets the engine pick one. */
internal data class EnvironmentDraft(
    val shell: String?,
    val shellError: UiText?,
    val paths: List<PathRow>,
    val variables: List<VariableRow>,
) {
    /** The rows a save sends, without those that were added and never filled in. */
    fun filled(): EnvironmentDraft =
        copy(
            paths = paths.filterNot { it.isBlank },
            variables = variables.filterNot { it.isBlank },
        )

    fun request(): UpdateEnvironmentRequest =
        UpdateEnvironmentRequest(
            shell = shell,
            extraPath = paths.map { it.path },
            variables = variables.map { EnvVar(key = it.key, value = it.value) },
        )

    /**
     * This draft once the engine stored [sent] as [environment], whose rows keep the order they
     * were sent in. Values edited since then stay.
     */
    fun withStored(sent: EnvironmentDraft, environment: Environment): EnvironmentDraft {
        val sentPaths = sent.paths.zip(environment.extraPath).associateBy { (row) -> row.id }
        val sentVariables =
            sent.variables.zip(environment.variables).associateBy { (row) -> row.id }
        return EnvironmentDraft(
            shell = if (shell == sent.shell) environment.shell else shell,
            shellError = null,
            paths =
                paths.map { row ->
                    val (before, stored) = sentPaths[row.id] ?: return@map row
                    row.copy(
                        stored = true,
                        path = if (row.path == before.path) stored else row.path,
                        error = null,
                    )
                },
            variables =
                variables.map { row ->
                    val (before, stored) = sentVariables[row.id] ?: return@map row
                    row.copy(
                        stored = true,
                        key = if (row.key == before.key) stored.key else row.key,
                        value = if (row.value == before.value) stored.value else row.value,
                        keyError = null,
                        valueError = null,
                    )
                },
        )
    }

    /**
     * This draft with each violation of [failure] at the shell or at the row that [sent] held at
     * the position it names, unless the value was edited since.
     */
    fun withViolations(sent: EnvironmentDraft, failure: ClientFailure): EnvironmentDraft {
        val sentPaths = sent.paths.withIndex().associateBy { it.value.id }
        val sentVariables = sent.variables.withIndex().associateBy { it.value.id }
        return copy(
            shellError =
                if (shell == sent.shell) fieldText(failure, Field.EnvironmentShell) else null,
            paths =
                paths.map { row ->
                    val (index, before) = sentPaths[row.id] ?: return@map row
                    val refused = fieldText(failure, Field.EnvironmentPath(index))
                    row.copy(error = refused.takeIf { row.path == before.path })
                },
            variables =
                variables.map { row ->
                    val (index, before) = sentVariables[row.id] ?: return@map row
                    val key = fieldText(failure, Field.EnvironmentVariableKey(index))
                    val value = fieldText(failure, Field.EnvironmentVariableValue(index))
                    row.copy(
                        keyError = key.takeIf { row.key == before.key },
                        valueError = value.takeIf { row.value == before.value },
                    )
                },
        )
    }
}
