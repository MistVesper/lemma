package io.github.mistvesper.lemma.ui.environment

import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R

/**
 * The editable directories searched before those in `PATH`, in search order. [onCommit] runs once a
 * row was edited.
 */
@Composable
internal fun PathSection(
    paths: List<PathRow>,
    onAdd: () -> Unit,
    onPathChange: (id: Int, path: String) -> Unit,
    onCommit: () -> Unit,
    onRemove: (id: Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val placeholder = stringResource(R.string.environment_path_placeholder)
    EnvironmentSection(
        title = stringResource(R.string.environment_path_title),
        description = stringResource(R.string.environment_path_description),
        emptyNote = stringResource(R.string.environment_no_paths).takeIf { paths.isEmpty() },
        addLabel = stringResource(R.string.environment_add_path),
        onAdd = onAdd,
        modifier = modifier,
    ) {
        paths.forEach { row ->
            key(row.id) {
                EnvironmentRow(
                    removeLabel =
                        stringResource(
                            R.string.environment_remove_path,
                            row.path.ifBlank { placeholder },
                        ),
                    onCommit = onCommit,
                    onRemove = { onRemove(row.id) },
                ) {
                    EnvironmentField(
                        value = row.path,
                        onValueChange = { onPathChange(row.id, it) },
                        placeholder = placeholder,
                        error = row.error,
                        onDone = onCommit,
                    )
                }
            }
        }
    }
}
