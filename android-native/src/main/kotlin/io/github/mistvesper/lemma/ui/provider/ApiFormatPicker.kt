package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.controlSurface

/** Chips choosing one of [options], or displaying the immutable format when [enabled] is false. */
@Composable
internal fun ApiFormatPicker(
    apiFormat: ApiFormat,
    options: List<ApiFormat>,
    onSelect: (ApiFormat) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    FlowRow(
        modifier = modifier.selectableGroup(),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        options.forEach { option ->
            val selected = option == apiFormat
            val interactionSource = remember { MutableInteractionSource() }
            Box(
                modifier =
                    Modifier.heightIn(min = 48.dp)
                        .controlSurface(interactionSource, LemmaTheme.shapes.md)
                        .then(if (selected) Modifier.selectedChip() else Modifier)
                        .selectable(
                            selected = selected,
                            interactionSource = interactionSource,
                            indication = LocalIndication.current,
                            role = Role.RadioButton,
                            enabled = enabled,
                            onClick = { onSelect(option) },
                        )
                        .padding(horizontal = 16.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = option.label(),
                    style = LemmaTheme.typography.body,
                    color =
                        if (selected) LemmaTheme.colors.text else LemmaTheme.colors.textSecondary,
                )
            }
        }
    }
}

/** Marks the chosen chip with the `selected` fill and an outline. */
@Composable
@ReadOnlyComposable
private fun Modifier.selectedChip(): Modifier =
    background(LemmaTheme.colors.selected)
        .border(1.dp, LemmaTheme.colors.outline, LemmaTheme.shapes.md)

@Composable
@ReadOnlyComposable
private fun ApiFormat.label(): String =
    stringResource(
        when (this) {
            ApiFormat.OPEN_AI_RESPONSES -> R.string.provider_api_format_openai_responses
            ApiFormat.ANTHROPIC_MESSAGES -> R.string.provider_api_format_anthropic_messages
            ApiFormat.GOOGLE_GENERATIVE_AI -> R.string.provider_api_format_google_generative_ai
            ApiFormat.OPEN_AI_CHAT_COMPLETIONS ->
                R.string.provider_api_format_openai_chat_completions
        }
    )
