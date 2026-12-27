package io.github.mistvesper.lemma.ui.environment

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.ListItemDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ShellOption
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.ui.components.ErrorLine
import io.github.mistvesper.lemma.ui.components.LemmaOptionRow
import io.github.mistvesper.lemma.ui.components.LemmaSettingsGroup

/**
 * Chooses the shell that runs commands among [available], of which the engine picks the first one
 * while [shell] is null. A host with a single shell shows it read-only.
 */
@Composable
internal fun ShellSection(
    available: List<ShellOption>,
    shell: String?,
    error: UiText?,
    enabled: Boolean,
    onSelect: (String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val selectable = enabled && available.size > 1
    val options = if (available.size > 1 || shell != null) available else emptyList()
    val count = options.size + 1
    LemmaSettingsGroup(
        label = stringResource(R.string.environment_shell_title),
        modifier = modifier,
        description = stringResource(R.string.environment_shell_description),
    ) {
        Column(
            modifier = Modifier.selectableGroup(),
            verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
        ) {
            LemmaOptionRow(
                title =
                    stringResource(
                        R.string.environment_shell_auto,
                        available.firstOrNull()?.label.orEmpty(),
                    ),
                selected = shell == null,
                index = 0,
                count = count,
                onClick = { onSelect(null) },
                enabled = selectable,
            )
            options.forEachIndexed { index, option ->
                LemmaOptionRow(
                    title = option.label,
                    selected = shell == option.id,
                    index = index + 1,
                    count = count,
                    onClick = { onSelect(option.id) },
                    enabled = selectable,
                )
            }
        }
        ErrorLine(error, modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp))
    }
}
