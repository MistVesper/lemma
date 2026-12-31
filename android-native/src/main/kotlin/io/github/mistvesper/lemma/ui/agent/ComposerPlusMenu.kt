package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.WebSearchMode
import io.github.mistvesper.lemma.theme.DISABLED_ALPHA
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenu
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenuItem
import io.github.mistvesper.lemma.ui.components.controlSurface

/**
 * The composer `+` menu: web search mode radio group and shortcut to the request parameters sheet.
 */
@Composable
internal fun ComposerPlusMenu(
    webSearchMode: WebSearchMode,
    builtinWebSearch: Boolean,
    enabled: Boolean,
    onWebSearchModeChange: (WebSearchMode) -> Unit,
    onOpenRequestParams: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var expanded by remember { mutableStateOf(false) }
    val interactionSource = remember { MutableInteractionSource() }

    Box(modifier = modifier) {
        Box(
            modifier =
                Modifier.minimumInteractiveComponentSize()
                    .size(28.dp)
                    .alpha(if (enabled) 1f else DISABLED_ALPHA)
                    .controlSurface(interactionSource, LemmaTheme.shapes.sm)
                    .clickable(
                        enabled = enabled,
                        interactionSource = interactionSource,
                        indication = LocalIndication.current,
                        role = Role.Button,
                        onClick = { expanded = true },
                    ),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                painter = painterResource(R.drawable.icon_plus),
                contentDescription = stringResource(R.string.session_composer_menu),
                tint = LemmaTheme.colors.textSecondary,
                modifier = Modifier.size(16.dp),
            )
        }
        LemmaDropdownMenu(expanded = expanded, onDismiss = { expanded = false }) {
            Text(
                text = stringResource(R.string.session_web_search),
                style = LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
                color = LemmaTheme.colors.textSecondary,
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
            )
            WebSearchModeOption(
                label = stringResource(R.string.session_web_search_off),
                selected = webSearchMode == WebSearchMode.OFF,
                enabled = true,
                onClick = {
                    expanded = false
                    onWebSearchModeChange(WebSearchMode.OFF)
                },
            )
            WebSearchModeOption(
                label = stringResource(R.string.session_web_search_builtin),
                selected = webSearchMode == WebSearchMode.BUILTIN,
                enabled = builtinWebSearch,
                onClick = {
                    expanded = false
                    onWebSearchModeChange(WebSearchMode.BUILTIN)
                },
            )
            WebSearchModeOption(
                label = stringResource(R.string.session_web_search_tool),
                selected = webSearchMode == WebSearchMode.TOOL,
                enabled = true,
                onClick = {
                    expanded = false
                    onWebSearchModeChange(WebSearchMode.TOOL)
                },
            )
            if (!builtinWebSearch) {
                Text(
                    text = stringResource(R.string.session_web_search_builtin_unavailable),
                    style = LemmaTheme.typography.caption,
                    color = LemmaTheme.colors.textTertiary,
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 4.dp),
                )
            }
            HorizontalDivider(
                color = LemmaTheme.colors.border,
                modifier = Modifier.padding(vertical = 4.dp),
            )
            LemmaDropdownMenuItem(
                title = stringResource(R.string.session_request_params),
                icon = R.drawable.icon_sliders_horizontal,
                onClick = {
                    expanded = false
                    onOpenRequestParams()
                },
            )
        }
    }
}

@Composable
private fun WebSearchModeOption(
    label: String,
    selected: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    DropdownMenuItem(
        text = {
            Text(
                text = label,
                style = LemmaTheme.typography.body,
                color = if (enabled) LemmaTheme.colors.text else LemmaTheme.colors.textTertiary,
            )
        },
        trailingIcon =
            if (selected) {
                {
                    Icon(
                        painter = painterResource(R.drawable.icon_check),
                        contentDescription = null,
                        tint = LemmaTheme.colors.primary,
                        modifier = Modifier.size(18.dp),
                    )
                }
            } else {
                null
            },
        enabled = enabled,
        onClick = onClick,
        modifier =
            Modifier.semantics {
                role = Role.RadioButton
                this.selected = selected
            },
    )
}
