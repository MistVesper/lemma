package io.github.mistvesper.lemma.ui.agent

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.surface.SurfaceStatus
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet

/**
 * A sheet of the tokens a session with [status] used: how much of [contextWindow] its active path
 * fills, then the total of every reply, leaving out the details no provider reported.
 */
@Composable
internal fun UsageSheet(status: SurfaceStatus, contextWindow: Long?, onDismiss: () -> Unit) {
    LemmaBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.session_usage_title),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            contextText(status, contextWindow)?.let {
                Text(
                    text = it,
                    style = LemmaTheme.typography.body,
                    color = LemmaTheme.colors.foreground,
                )
            }
            status.totalUsage?.let { usage ->
                UsageRow(R.string.session_usage_input, usage.input)
                UsageRow(R.string.session_usage_cache_read, usage.cacheRead)
                UsageRow(R.string.session_usage_cache_write, usage.cacheWrite)
                UsageRow(R.string.session_usage_output, usage.output)
                UsageRow(R.string.session_usage_reasoning, usage.reasoning)
            }
        }
    }
}

@Composable
private fun UsageRow(@StringRes label: Int, tokens: Long?) {
    if (tokens == null) return
    Row(modifier = Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}) {
        Text(
            text = stringResource(label),
            style = LemmaTheme.typography.body,
            color = LemmaTheme.colors.mutedForeground,
            modifier = Modifier.weight(1f),
        )
        Text(
            text = formatTokens(tokens),
            style = LemmaTheme.typography.body.copy(fontFeatureSettings = "tnum"),
            color = LemmaTheme.colors.foreground,
        )
    }
}
