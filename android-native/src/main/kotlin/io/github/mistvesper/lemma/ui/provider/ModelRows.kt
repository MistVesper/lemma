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
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.rowTitle
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSwitch
import io.github.mistvesper.lemma.ui.components.settingsCard

/** Models with their ID below a differing name, a button to remove each, and its enabled switch. */
@Composable
internal fun ModelRows(
    models: List<Model>,
    onEnabledChange: (String, Boolean) -> Unit,
    onRemove: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth().settingsCard()) {
        models.forEachIndexed { index, model ->
            if (index > 0) {
                HorizontalDivider(
                    color = LemmaTheme.colors.border,
                    modifier = Modifier.padding(start = 16.dp),
                )
            }
            ModelRow(
                model = model,
                onEnabledChange = { onEnabledChange(model.id, it) },
                onRemove = { onRemove(model.id) },
            )
        }
    }
}

@Composable
private fun ModelRow(model: Model, onEnabledChange: (Boolean) -> Unit, onRemove: () -> Unit) {
    val switchLabel = stringResource(R.string.provider_enable_named, model.id)
    Row(
        modifier =
            Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = 16.dp, end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f).padding(vertical = 8.dp)) {
            Text(
                text = model.name,
                style = LemmaTheme.typography.rowTitle,
                color = LemmaTheme.colors.text,
            )
            if (model.name != model.id) {
                Text(
                    text = model.id,
                    style = LemmaTheme.typography.caption.copy(fontFamily = LemmaMonoFontFamily),
                    color = LemmaTheme.colors.textTertiary,
                )
            }
        }
        LemmaIconButton(
            icon = R.drawable.icon_trash_2,
            contentDescription = stringResource(R.string.provider_remove_model),
            onClick = onRemove,
            tint = LemmaTheme.colors.textSecondary,
        )
        LemmaSwitch(
            checked = model.enabled,
            onCheckedChange = onEnabledChange,
            modifier = Modifier.semantics { contentDescription = switchLabel },
        )
    }
}
