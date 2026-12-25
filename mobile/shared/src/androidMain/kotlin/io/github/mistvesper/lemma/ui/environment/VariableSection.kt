package io.github.mistvesper.lemma.ui.environment

import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.environment_add_variable
import lemma.mobile.shared.generated.resources.environment_key_placeholder
import lemma.mobile.shared.generated.resources.environment_no_variables
import lemma.mobile.shared.generated.resources.environment_remove_variable
import lemma.mobile.shared.generated.resources.environment_value_placeholder
import lemma.mobile.shared.generated.resources.environment_variables_description
import lemma.mobile.shared.generated.resources.environment_variables_title
import org.jetbrains.compose.resources.stringResource

/** The editable variables set for every command, each a name above its plaintext value. */
@Composable
internal fun VariableSection(
    variables: List<VariableRow>,
    enabled: Boolean,
    onAdd: () -> Unit,
    onKeyChange: (id: Int, key: String) -> Unit,
    onValueChange: (id: Int, value: String) -> Unit,
    onRemove: (id: Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val keyPlaceholder = stringResource(Res.string.environment_key_placeholder)
    EnvironmentSection(
        title = stringResource(Res.string.environment_variables_title),
        description = stringResource(Res.string.environment_variables_description),
        emptyNote =
            stringResource(Res.string.environment_no_variables).takeIf { variables.isEmpty() },
        addLabel = stringResource(Res.string.environment_add_variable),
        enabled = enabled,
        onAdd = onAdd,
        modifier = modifier,
    ) {
        variables.forEach { row ->
            key(row.id) {
                EnvironmentRow(
                    removeLabel =
                        stringResource(
                            Res.string.environment_remove_variable,
                            row.key.ifBlank { keyPlaceholder },
                        ),
                    enabled = enabled,
                    onRemove = { onRemove(row.id) },
                ) {
                    EnvironmentField(
                        value = row.key,
                        onValueChange = { onKeyChange(row.id, it) },
                        placeholder = keyPlaceholder,
                        error = row.keyError,
                        enabled = enabled,
                    )
                    EnvironmentField(
                        value = row.value,
                        onValueChange = { onValueChange(row.id, it) },
                        placeholder = stringResource(Res.string.environment_value_placeholder),
                        error = row.valueError,
                        enabled = enabled,
                    )
                }
            }
        }
    }
}
