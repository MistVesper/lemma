package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.rowTitle

/**
 * The switch that turns a provider or one of its endpoints on, named [label] when set, over an
 * optional [identifier] and above an optional [hint]; a page that shows it outside a settings group
 * puts it on a [settingsCard].
 */
@Composable
internal fun ProviderEnabledRow(
    enabled: Boolean,
    onChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    interactionEnabled: Boolean = true,
    hint: String? = null,
    label: String? = null,
    identifier: String? = null,
) {
    val haptics = LocalHapticFeedback.current
    Column(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier =
                Modifier.fillMaxWidth()
                    .heightIn(min = 56.dp)
                    .toggleable(
                        value = enabled,
                        role = Role.Switch,
                        enabled = interactionEnabled,
                        onValueChange = {
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            onChange(it)
                        },
                    )
                    .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
                Text(
                    text = label ?: stringResource(R.string.provider_enable_provider),
                    style = LemmaTheme.typography.rowTitle,
                    color = LemmaTheme.colors.text,
                )
                identifier?.let {
                    Text(
                        text = it,
                        style =
                            LemmaTheme.typography.caption.copy(fontFamily = LemmaMonoFontFamily),
                        color = LemmaTheme.colors.textTertiary,
                    )
                }
            }
            LemmaSwitch(
                checked = enabled,
                onCheckedChange = null,
                enabled = interactionEnabled,
            )
        }
        hint?.let {
            Text(
                text = it,
                style = LemmaTheme.typography.caption,
                color = LemmaTheme.colors.textTertiary,
                modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 12.dp),
            )
        }
    }
}
