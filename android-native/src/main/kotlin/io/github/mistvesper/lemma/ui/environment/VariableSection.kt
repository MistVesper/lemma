package io.github.mistvesper.lemma.ui.environment

import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R

/**
 * The editable variables set for every command, each a name above its plaintext value. [onCommit]
 * runs once a row was edited.
 */
@Composable
internal fun VariableSection(
    variables: List<VariableRow>,
    onAdd: () -> Unit,
    onKeyChange: (id: Int, key: String) -> Unit,
    onValueChange: (id: Int, value: String) -> Unit,
    onCommit: () -> Unit,
    onRemove: (id: Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val keyPlaceholder = stringResource(R.string.environment_key_placeholder)
    EnvironmentSection(
        title = stringResource(R.string.environment_variables_title),
        description = stringResource(R.string.environment_variables_description),
        emptyNote =
            stringResource(R.string.environment_no_variables).takeIf { variables.isEmpty() },
        addLabel = stringResource(R.string.environment_add_variable),
        onAdd = onAdd,
        modifier = modifier,
    ) {
        variables.forEach { row ->
            key(row.id) {
                EnvironmentRow(
                    removeLabel =
                        stringResource(
                            R.string.environment_remove_variable,
                            row.key.ifBlank { keyPlaceholder },
                        ),
                    onCommit = onCommit,
                    onRemove = { onRemove(row.id) },
                ) {
                    EnvironmentField(
                        value = row.key,
                        onValueChange = { onKeyChange(row.id, it) },
                        placeholder = keyPlaceholder,
                        error = row.keyError,
                        onDone = onCommit,
                    )
                    EnvironmentField(
                        value = row.value,
                        onValueChange = { onValueChange(row.id, it) },
                        placeholder = stringResource(R.string.environment_value_placeholder),
                        error = row.valueError,
                        onDone = onCommit,
                    )
                }
            }
        }
    }
}
