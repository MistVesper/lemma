package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.surface.SurfaceStatus
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.session_usage_cache_read
import lemma.mobile.shared.generated.resources.session_usage_cache_write
import lemma.mobile.shared.generated.resources.session_usage_input
import lemma.mobile.shared.generated.resources.session_usage_output
import lemma.mobile.shared.generated.resources.session_usage_reasoning
import lemma.mobile.shared.generated.resources.session_usage_title
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.stringResource

/**
 * A sheet of the tokens a session with [status] used: how much of [contextWindow] its active path
 * fills, then the total of every reply, leaving out the details no provider reported.
 */
@Composable
internal fun UsageSheet(status: SurfaceStatus, contextWindow: Long?, onDismiss: () -> Unit) {
    LemmaBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(Res.string.session_usage_title),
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
                UsageRow(Res.string.session_usage_input, usage.input)
                UsageRow(Res.string.session_usage_cache_read, usage.cacheRead)
                UsageRow(Res.string.session_usage_cache_write, usage.cacheWrite)
                UsageRow(Res.string.session_usage_output, usage.output)
                UsageRow(Res.string.session_usage_reasoning, usage.reasoning)
            }
        }
    }
}

@Composable
private fun UsageRow(label: StringResource, tokens: Long?) {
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
