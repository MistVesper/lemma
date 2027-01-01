package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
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
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaConfirmDialog
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSpinner
import io.github.mistvesper.lemma.ui.components.LemmaTextField
import io.github.mistvesper.lemma.ui.components.settingsCard

/** The editable models of an endpoint with a search by name or ID; removing one asks first. */
@Composable
internal fun ModelList(
    models: List<Model>,
    apiFormat: ApiFormat,
    baseUrl: String,
    fetching: Boolean,
    addingModels: Boolean,
    saveFailure: ClientFailure?,
    onFetch: () -> Unit,
    onAdd: (String) -> Unit,
    onEdit: (String) -> Unit,
    onRemove: (String) -> Unit,
    onEnabledChange: (String, Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    var query by rememberSaveable { mutableStateOf("") }
    var adding by rememberSaveable { mutableStateOf(false) }
    var newModel by rememberSaveable { mutableStateOf("") }
    var removingId by rememberSaveable { mutableStateOf<String?>(null) }
    val newModelFocus = remember { FocusRequester() }
    val text = query.trim()
    val visible = models.filter {
        it.name.contains(text, ignoreCase = true) || it.id.contains(text, ignoreCase = true)
    }
    val visibleIndices = remember(models, visible) { visible.map { models.indexOf(it) }.toSet() }
    val violationsById =
        remember(models, visible, saveFailure) {
            visible.associate { model ->
                model.id to modelRowViolations(saveFailure, models.indexOf(model))
            }
        }
    val listFailure =
        remember(saveFailure, visibleIndices) {
            listModelFailureNotice(saveFailure, visibleIndices)
        }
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
            if (addingModels) {
                Spacer(modifier = Modifier.height(8.dp))
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    LemmaSpinner()
                    Text(
                        text = stringResource(R.string.provider_loading_model_metadata),
                        style = LemmaTheme.typography.small,
                        color = LemmaTheme.colors.textSecondary,
                    )
                }
            }
            listFailure?.let { notice ->
                Spacer(modifier = Modifier.height(8.dp))
                FailureNoticeText(notice = notice)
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
            ModelRows(
                models = visible,
                apiFormat = apiFormat,
                baseUrl = baseUrl,
                violationsById = violationsById,
                onEdit = onEdit,
                onEnabledChange = onEnabledChange,
                onRemove = { removingId = it },
            )
        }
    }
    models
        .find { it.id == removingId }
        ?.let { model ->
            LemmaConfirmDialog(
                title = stringResource(R.string.provider_remove_model_title, model.name),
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
