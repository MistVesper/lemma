package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaConfirmDialog
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaTextField
import io.github.mistvesper.lemma.ui.components.settingsCard

/**
 * The editable models of a custom provider and their tool-calling feature; removing one asks first.
 */
@Composable
internal fun ModelList(
    models: List<Model>,
    fetching: Boolean,
    onFetch: () -> Unit,
    onAdd: (String) -> Unit,
    onRemove: (String) -> Unit,
    onToolCallingChange: (String, Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    var query by rememberSaveable { mutableStateOf("") }
    var adding by rememberSaveable { mutableStateOf(false) }
    var newModel by rememberSaveable { mutableStateOf("") }
    var removingId by rememberSaveable { mutableStateOf<String?>(null) }
    val newModelFocus = remember { FocusRequester() }
    val visible = models.filter { it.id.contains(query.trim(), ignoreCase = true) }
    val closeAdding = {
        adding = false
        newModel = ""
    }

    Column(modifier = modifier.fillMaxWidth()) {
        Column(modifier = Modifier.fillMaxWidth().settingsCard().padding(16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = stringResource(R.string.provider_model_list),
                    style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
                    color = LemmaTheme.colors.text,
                    modifier = Modifier.weight(1f),
                )
                LemmaButton(
                    text = stringResource(R.string.provider_fetch_model_list),
                    onClick = onFetch,
                    variant = LemmaButtonVariant.Secondary,
                    enabled = !fetching,
                    icon = R.drawable.icon_refresh_cw,
                )
                Spacer(modifier = Modifier.width(4.dp))
                LemmaIconButton(
                    icon = R.drawable.icon_plus,
                    contentDescription = stringResource(R.string.provider_add_model),
                    onClick = { adding = !adding },
                )
            }
            Text(
                text = stringResource(R.string.provider_tool_calling_desc),
                style = LemmaTheme.typography.caption,
                color = LemmaTheme.colors.textTertiary,
                modifier = Modifier.padding(top = 4.dp),
            )
            if (models.isNotEmpty()) {
                Spacer(modifier = Modifier.height(8.dp))
                LemmaTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = stringResource(R.string.provider_model_search_placeholder),
                    leadingIcon = R.drawable.icon_search,
                )
            }
            if (adding) {
                SideEffect(Unit) { newModelFocus.requestFocus() }
                Spacer(modifier = Modifier.height(8.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    LemmaTextField(
                        value = newModel,
                        onValueChange = { newModel = it },
                        placeholder = stringResource(R.string.provider_model_placeholder),
                        modifier = Modifier.weight(1f),
                        focusRequester = newModelFocus,
                    )
                    LemmaIconButton(
                        icon = R.drawable.icon_check,
                        contentDescription = stringResource(R.string.provider_add_model),
                        onClick = {
                            onAdd(newModel)
                            closeAdding()
                        },
                    )
                    LemmaIconButton(
                        icon = R.drawable.icon_x,
                        contentDescription = stringResource(R.string.common_cancel),
                        onClick = closeAdding,
                    )
                }
            }
        }
        Spacer(modifier = Modifier.height(12.dp))
        if (visible.isEmpty()) {
            Text(
                text =
                    stringResource(
                        if (models.isEmpty()) R.string.provider_empty_models
                        else R.string.provider_no_models
                    ),
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.textSecondary,
                modifier = Modifier.padding(vertical = 8.dp),
            )
        } else {
            ModelFeatureList(
                models = visible,
                onToolCallingChange = onToolCallingChange,
                onRemove = { removingId = it },
            )
        }
    }
    models
        .find { it.id == removingId }
        ?.let { model ->
            LemmaConfirmDialog(
                title = stringResource(R.string.provider_remove_model_title, model.id),
                description = stringResource(R.string.provider_remove_model_desc),
                confirmLabel = stringResource(R.string.provider_remove_model),
                dismissLabel = stringResource(R.string.common_cancel),
                destructive = true,
                onConfirm = {
                    removingId = null
                    onRemove(model.id)
                },
                onDismiss = { removingId = null },
            )
        }
}
