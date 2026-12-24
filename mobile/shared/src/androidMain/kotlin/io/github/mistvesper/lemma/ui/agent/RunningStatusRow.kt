package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.surface.RunView
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.time.Clock
import kotlinx.coroutines.delay
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.agent_queued_count
import lemma.mobile.shared.generated.resources.agent_reconnecting
import lemma.mobile.shared.generated.resources.agent_running_tool
import lemma.mobile.shared.generated.resources.agent_stop_short
import lemma.mobile.shared.generated.resources.agent_thinking_in_progress
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringResource

private const val TICK_MILLIS = 100L

/**
 * What [run] does now, how many messages wait for its turn, the time since that turn's question
 * ticking on the frame clock, and an action that stops the turn; a warning color marks a broken
 * watch.
 */
@Composable
internal fun RunningStatusRow(run: RunView, onStop: () -> Unit) {
    val startedAt = run.startedAt
    val elapsed by
        produceState<Long?>(null, startedAt) {
            if (startedAt == null) {
                value = null
                return@produceState
            }
            val before = Clock.System.now().toEpochMilliseconds() - startedAt
            val start = withFrameMillis { it }
            while (true) {
                value = (before + withFrameMillis { it } - start).coerceAtLeast(0)
                delay(TICK_MILLIS)
            }
        }
    ComposerSection {
        Row(
            modifier = Modifier.fillMaxWidth().padding(start = 12.dp, end = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier =
                    Modifier.size(6.dp)
                        .background(
                            if (run.reconnecting) LemmaTheme.colors.warning
                            else LemmaTheme.colors.brand,
                            CircleShape,
                        )
            )
            Text(
                text = run.activity(),
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.foreground,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (run.queuedCount > 0) {
                Text(
                    text =
                        pluralStringResource(
                            Res.plurals.agent_queued_count,
                            run.queuedCount,
                            run.queuedCount,
                        ),
                    style = LemmaTheme.typography.caption,
                    color = LemmaTheme.colors.mutedForeground,
                    maxLines = 1,
                )
            }
            elapsed?.let {
                Text(
                    text = formatDuration(it, live = true),
                    style = LemmaTheme.typography.caption.copy(fontFeatureSettings = "tnum"),
                    color = LemmaTheme.colors.subtleForeground,
                )
            }
            ComposerAction(
                text = stringResource(Res.string.agent_stop_short),
                primary = false,
                onClick = onStop,
            )
        }
    }
}

@Composable
private fun RunView.activity(): String {
    val tool = runningTool
    return when {
        reconnecting -> stringResource(Res.string.agent_reconnecting)
        tool == null -> stringResource(Res.string.agent_thinking_in_progress)
        else -> stringResource(Res.string.agent_running_tool, tool)
    }
}
