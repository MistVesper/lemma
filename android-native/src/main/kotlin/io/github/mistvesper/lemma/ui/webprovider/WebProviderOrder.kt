package io.github.mistvesper.lemma.ui.webprovider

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
import io.github.mistvesper.lemma.core.WebProvider
import io.github.mistvesper.lemma.core.WebProviderKind
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.rowTitle
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSettingsGroup
import io.github.mistvesper.lemma.ui.components.settingsCard

/**
 * The order [providers] are tried in, where those not in use say so, as does the group when none is
 * active.
 */
@Composable
internal fun WebProviderOrder(
    title: String,
    providers: List<WebProvider>,
    onMove: (id: String, direction: Int) -> Unit,
) {
    LemmaSettingsGroup(
        label = title,
        description =
            if (providers.any { it.isActive }) null
            else stringResource(R.string.provider_web_inactive_tool),
    ) {
        Column(modifier = Modifier.fillMaxWidth().settingsCard()) {
            providers.forEachIndexed { index, provider ->
                if (index > 0) HorizontalDivider(color = LemmaTheme.colors.border)
                Row(
                    modifier = Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = provider.name,
                        style = LemmaTheme.typography.rowTitle,
                        color = LemmaTheme.colors.text,
                        modifier = Modifier.weight(1f),
                    )
                    if (!provider.enabled) {
                        Text(
                            text = stringResource(R.string.provider_status_disabled),
                            style = LemmaTheme.typography.caption,
                            color = LemmaTheme.colors.textTertiary,
                            modifier = Modifier.padding(horizontal = 4.dp),
                        )
                    }
                    LemmaIconButton(
                        icon = R.drawable.icon_arrow_up,
                        contentDescription =
                            stringResource(R.string.provider_web_move_up, provider.name),
                        onClick = { onMove(provider.id, -1) },
                        enabled = index > 0,
                        tint = LemmaTheme.colors.textSecondary,
                    )
                    LemmaIconButton(
                        icon = R.drawable.icon_arrow_down,
                        contentDescription =
                            stringResource(R.string.provider_web_move_down, provider.name),
                        onClick = { onMove(provider.id, 1) },
                        enabled = index < providers.lastIndex,
                        tint = LemmaTheme.colors.textSecondary,
                    )
                }
            }
        }
    }
}

/** Whether the engine can use the backend: it is on and has the key a hosted one needs. */
private val WebProvider.isActive: Boolean
    get() = enabled && (kind == WebProviderKind.NATIVE || apiKey.isNotBlank())
