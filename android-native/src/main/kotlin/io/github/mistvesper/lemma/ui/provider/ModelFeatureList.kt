package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.rowTitle
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSwitch
import io.github.mistvesper.lemma.ui.components.settingsCard

/**
 * Models with a switch for their tool calling, or, without [onToolCallingChange], a plain note on
 * those that support it.
 */
@Composable
internal fun ModelFeatureList(
    models: List<Model>,
    modifier: Modifier = Modifier,
    onToolCallingChange: ((String, Boolean) -> Unit)? = null,
    onRemove: ((String) -> Unit)? = null,
) {
    Column(modifier = modifier.fillMaxWidth().settingsCard()) {
        models.forEachIndexed { index, model ->
            if (index > 0) {
                HorizontalDivider(
                    color = LemmaTheme.colors.border,
                    modifier = Modifier.padding(start = 16.dp),
                )
            }
            Row(
                modifier =
                    Modifier.fillMaxWidth()
                        .heightIn(min = 56.dp)
                        .padding(start = 16.dp, end = if (onRemove == null) 16.dp else 0.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = model.id,
                    style = LemmaTheme.typography.rowTitle,
                    color = LemmaTheme.colors.text,
                    modifier = Modifier.weight(1f),
                )
                if (onToolCallingChange != null || model.capabilities.tools) {
                    Text(
                        text = stringResource(R.string.provider_tool_calling),
                        style = LemmaTheme.typography.caption,
                        color = LemmaTheme.colors.textSecondary,
                        modifier = Modifier.padding(start = 8.dp),
                    )
                }
                onToolCallingChange?.let { change ->
                    LemmaSwitch(
                        checked = model.capabilities.tools,
                        onCheckedChange = { change(model.id, it) },
                        modifier = Modifier.padding(start = 8.dp),
                    )
                }
                onRemove?.let { remove ->
                    LemmaIconButton(
                        icon = R.drawable.icon_x,
                        contentDescription = stringResource(R.string.provider_remove_model),
                        onClick = { remove(model.id) },
                        tint = LemmaTheme.colors.textSecondary,
                    )
                }
            }
        }
    }
}
