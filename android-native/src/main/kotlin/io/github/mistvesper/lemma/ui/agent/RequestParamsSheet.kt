package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ParamControl
import io.github.mistvesper.lemma.core.ParamControlVariant
import io.github.mistvesper.lemma.core.ParamState
import io.github.mistvesper.lemma.i18n.modelFeatureDescription
import io.github.mistvesper.lemma.i18n.modelFeatureLabel
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSwitch

/**
 * Bottom sheet of the selected model's request parameters (and built-in web search parameters when
 * built-in search mode is active).
 */
@Composable
internal fun RequestParamsSheet(
    params: List<ParamControl>,
    onChange: (String, ParamState) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    LemmaBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.session_request_params),
        modifier = modifier,
    ) {
        if (params.isEmpty()) {
            Text(
                text = stringResource(R.string.session_no_request_params),
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.textSecondary,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth().padding(vertical = 20.dp),
            )
        } else {
            LazyColumn(
                modifier = Modifier.weight(1f, fill = false),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                itemsIndexed(params, key = { _, item -> item.name }) { index, param ->
                    if (index > 0) {
                        HorizontalDivider(color = LemmaTheme.colors.border)
                        Spacer(modifier = Modifier.height(12.dp))
                    }
                    RequestParamRow(
                        param = param,
                        onChange = { next -> onChange(param.name, next) },
                    )
                }
            }
        }
    }
}

@Composable
private fun RequestParamRow(param: ParamControl, onChange: (ParamState) -> Unit) {
    val label = modelFeatureLabel(param.name)?.let { stringResource(it) } ?: param.name
    val description = modelFeatureDescription(param.name)?.let { stringResource(it) }
    var helpExpanded by remember(param.name) { mutableStateOf(false) }
    val state = param.paramState()
    val enabled = state.isOn()
    val focusManager = LocalFocusManager.current

    Column(modifier = Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = label,
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            LemmaIconButton(
                icon = R.drawable.icon_circle_question_mark,
                contentDescription = stringResource(R.string.session_param_help, label),
                onClick = { helpExpanded = !helpExpanded },
                tint = LemmaTheme.colors.textSecondary,
            )
            Spacer(modifier = Modifier.weight(1f))
            LemmaSwitch(
                checked = enabled,
                onCheckedChange = { nextOn ->
                    focusManager.clearFocus()
                    onChange(state.withOn(nextOn))
                },
                modifier = Modifier.semantics { contentDescription = label },
            )
        }
        if (helpExpanded) {
            Column(
                modifier =
                    Modifier.fillMaxWidth()
                        .clip(LemmaTheme.shapes.md)
                        .background(LemmaTheme.colors.fill)
                        .padding(10.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    text = param.meta.wire,
                    style = LemmaTheme.typography.caption.copy(fontFamily = LemmaMonoFontFamily),
                    color = LemmaTheme.colors.textSecondary,
                )
                description?.let {
                    Text(
                        text = it,
                        style = LemmaTheme.typography.small,
                        color = LemmaTheme.colors.textSecondary,
                    )
                }
            }
        }
        if (enabled) {
            RequestParamValueField(param = param, label = label, onChange = onChange)
        }
    }
}

@Composable
private fun RequestParamValueField(
    param: ParamControl,
    label: String,
    onChange: (ParamState) -> Unit,
) {
    when (val variant = param.variant) {
        is ParamControlVariant.Bool,
        is ParamControlVariant.Choice ->
            ParamChoiceSelect(param = param, label = label, onChange = onChange)
        is ParamControlVariant.Int -> {
            val state = variant.state as? ParamState.Int ?: return
            IntParamField(
                label = label,
                value = state.value,
                min = variant.min,
                max = variant.max,
                step = variant.step,
                onChange = { next -> onChange(state.copy(value = next)) },
            )
        }
        is ParamControlVariant.Float -> {
            val state = variant.state as? ParamState.Float ?: return
            FloatParamField(
                label = label,
                value = state.value,
                min = variant.min,
                max = variant.max,
                step = variant.step,
                onChange = { next -> onChange(state.copy(value = next)) },
            )
        }
        is ParamControlVariant.StringList -> {
            val state = variant.state as? ParamState.StringList ?: return
            StopSequencesField(
                label = label,
                value = state.value,
                max = variant.maxItems,
                onChange = { next -> onChange(state.copy(value = next)) },
            )
        }
    }
}

private fun ParamState.isOn(): Boolean =
    when (this) {
        is ParamState.Bool -> on
        is ParamState.Choice -> on
        is ParamState.Int -> on
        is ParamState.Float -> on
        is ParamState.StringList -> on
    }

private fun ParamState.withOn(nextOn: Boolean): ParamState =
    when (this) {
        is ParamState.Bool -> copy(on = nextOn)
        is ParamState.Choice -> copy(on = nextOn)
        is ParamState.Int -> copy(on = nextOn)
        is ParamState.Float -> copy(on = nextOn)
        is ParamState.StringList -> copy(on = nextOn)
    }
