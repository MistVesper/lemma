package io.github.mistvesper.lemma.ui.environment

import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.environment_add_path
import lemma.mobile.shared.generated.resources.environment_no_paths
import lemma.mobile.shared.generated.resources.environment_path_description
import lemma.mobile.shared.generated.resources.environment_path_placeholder
import lemma.mobile.shared.generated.resources.environment_path_title
import lemma.mobile.shared.generated.resources.environment_remove_path
import org.jetbrains.compose.resources.stringResource

/** The editable directories searched before those in `PATH`, in search order. */
@Composable
internal fun PathSection(
    paths: List<PathRow>,
    enabled: Boolean,
    onAdd: () -> Unit,
    onPathChange: (id: Int, path: String) -> Unit,
    onRemove: (id: Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val placeholder = stringResource(Res.string.environment_path_placeholder)
    EnvironmentSection(
        title = stringResource(Res.string.environment_path_title),
        description = stringResource(Res.string.environment_path_description),
        emptyNote = stringResource(Res.string.environment_no_paths).takeIf { paths.isEmpty() },
        addLabel = stringResource(Res.string.environment_add_path),
        enabled = enabled,
        onAdd = onAdd,
        modifier = modifier,
    ) {
        paths.forEach { row ->
            key(row.id) {
                EnvironmentRow(
                    removeLabel =
                        stringResource(
                            Res.string.environment_remove_path,
                            row.path.ifBlank { placeholder },
                        ),
                    enabled = enabled,
                    onRemove = { onRemove(row.id) },
                ) {
                    EnvironmentField(
                        value = row.path,
                        onValueChange = { onPathChange(row.id, it) },
                        placeholder = placeholder,
                        error = row.error,
                        enabled = enabled,
                    )
                }
            }
        }
    }
}
