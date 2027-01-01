package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaIconButton

/** The default [value] of a boolean parameter; picking null leaves the field out of requests. */
@Composable
internal fun BoolOptions(
    value: Boolean?,
    onPick: (Boolean?) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth().selectableGroup()) {
        OptionsLabel(text = stringResource(R.string.provider_default_value))
        UnsetOption(selected = value == null, onClick = { onPick(null) })
        listOf(true, false).forEach { option ->
            WireOption(
                wire = option.toString(),
                selected = value == option,
                enabled = true,
                onClick = { onPick(option) },
            )
        }
    }
}

/**
 * The default value of a choice parameter among the values its [domain] allows, and a button on
 * each of its [choices] that allows or drops it; the last allowed value stays.
 */
@Composable
internal fun EnumOptions(
    choices: List<String>,
    domain: ParamDomain.Enum,
    onPick: (String?) -> Unit,
    onAllowedChange: (List<String>) -> Unit,
    modifier: Modifier = Modifier,
) {
    val allowed = domain.values
    Column(modifier = modifier.fillMaxWidth().selectableGroup()) {
        OptionsLabel(text = stringResource(R.string.provider_default_value))
        UnsetOption(selected = domain.defaultValue == null, onClick = { onPick(null) })
        OptionsLabel(text = stringResource(R.string.provider_custom_options))
        choices.forEach { choice ->
            val offered = choice in allowed
            Row(verticalAlignment = Alignment.CenterVertically) {
                WireOption(
                    wire = choice,
                    selected = domain.defaultValue == choice,
                    enabled = offered,
                    onClick = { onPick(choice) },
                    modifier = Modifier.weight(1f),
                )
                LemmaIconButton(
                    icon = if (offered) R.drawable.icon_x else R.drawable.icon_plus,
                    contentDescription =
                        stringResource(
                            if (offered) R.string.provider_unmount_feature
                            else R.string.provider_mount_feature,
                            choice,
                        ),
                    onClick = {
                        onAllowedChange(choices.filter { (it in allowed) != (it == choice) })
                    },
                    enabled = !offered || allowed.size > 1,
                    tint = LemmaTheme.colors.textSecondary,
                )
            }
        }
    }
}

@Composable
private fun OptionsLabel(text: String) {
    Text(
        text = text,
        style = LemmaTheme.typography.small.copy(fontWeight = FontWeight.Medium),
        color = LemmaTheme.colors.textSecondary,
        modifier = Modifier.padding(vertical = 4.dp),
    )
}

@Composable
private fun UnsetOption(selected: Boolean, onClick: () -> Unit) {
    OptionRow(
        text = stringResource(R.string.provider_not_sent),
        fontFamily = null,
        selected = selected,
        enabled = true,
        onClick = onClick,
    )
}

@Composable
private fun WireOption(
    wire: String,
    selected: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    OptionRow(
        text = wire,
        fontFamily = LemmaMonoFontFamily,
        selected = selected,
        enabled = enabled,
        onClick = onClick,
        modifier = modifier,
    )
}

@Composable
private fun OptionRow(
    text: String,
    fontFamily: FontFamily?,
    selected: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(LemmaTheme.shapes.md)
                .selectable(
                    selected = selected,
                    enabled = enabled,
                    role = Role.RadioButton,
                    onClick = onClick,
                )
                .padding(horizontal = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = text,
            style = LemmaTheme.typography.body.copy(fontFamily = fontFamily),
            color = if (enabled) LemmaTheme.colors.text else LemmaTheme.colors.textTertiary,
            modifier = Modifier.weight(1f),
        )
        if (selected) {
            Icon(
                painter = painterResource(R.drawable.icon_check),
                contentDescription = null,
                tint = LemmaTheme.colors.primary,
                modifier = Modifier.size(20.dp),
            )
        }
    }
}
