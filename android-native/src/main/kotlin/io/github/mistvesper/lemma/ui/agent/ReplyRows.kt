package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.surface.TurnState
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaCopyButton
import io.github.mistvesper.lemma.ui.components.MarkdownChunkView

/**
 * The timeline of the steps [row]'s reply took, whose steps open with [onOpenStep], and the
 * thinking indicator while the reply has nothing to show yet.
 */
@Composable
internal fun ReplySteps(
    row: MessageRow.Steps,
    onOpenStep: (stepId: String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (row.steps.isNotEmpty()) StepTimeline(row.steps, row.summary, row.key, onOpenStep)
        if (row.pending) ThinkingLoader()
    }
}

/** One markdown chunk of a reply's text; opening a code block calls [onOpenCode]. */
@Composable
internal fun ReplyText(
    row: MessageRow.Text,
    onOpenCode: (messageId: String, blockIndex: Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    SelectionContainer(modifier = modifier) {
        MarkdownChunkView(
            chunk = row.chunk,
            onOpenCode = { blockIndex, _, _ -> onOpenCode(row.messageId, blockIndex) },
        )
    }
}

/**
 * How [row]'s turn ended: the failure line of a failed turn, or the actions on the reply's text and
 * [onRegenerate], below a stop notice for a stopped turn and beside the [source] of the reply, its
 * duration, and the tokens of the turn for a done one.
 */
@Composable
internal fun ReplyOutcome(
    row: MessageRow.Outcome,
    source: MessageSource?,
    onRegenerate: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    when (val state = row.state) {
        TurnState.Aborted ->
            Column(modifier = modifier) {
                Text(
                    text = stringResource(R.string.agent_aborted_notice),
                    style = LemmaTheme.typography.small,
                    color = LemmaTheme.colors.textTertiary,
                )
                MessageActions(
                    content = row.reply?.text.orEmpty(),
                    source = null,
                    duration = null,
                    usage = null,
                    onRegenerate = onRegenerate,
                )
            }
        is TurnState.Failed -> FailureNoticeText(failureNotice(state.v1), modifier)
        TurnState.Done ->
            Column(modifier = modifier) {
                if (row.reply?.contentFiltered == true) {
                    Text(
                        text = stringResource(R.string.session_content_filtered),
                        style = LemmaTheme.typography.small,
                        color = LemmaTheme.colors.textTertiary,
                    )
                }
                MessageActions(
                    content = row.reply?.text.orEmpty(),
                    source = source,
                    duration = row.reply?.elapsedMs?.let(::formatDuration),
                    usage = row.usage?.let { usageText(it) },
                    onRegenerate = onRegenerate,
                )
            }
        TurnState.Open,
        TurnState.Unanswered -> Unit
    }
}

/**
 * The buttons for [content] and [onRegenerate] beside [source], [duration], and [usage]; as the row
 * narrows, the provider is cut first, then the usage and duration, and the model last.
 */
@Composable
private fun MessageActions(
    content: String,
    source: MessageSource?,
    duration: String?,
    usage: String?,
    onRegenerate: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val hasButton = content.isNotEmpty() || onRegenerate != null
    val hasMeta = source != null || duration != null || usage != null
    if (!hasButton && !hasMeta) return
    Row(
        modifier = if (hasButton) modifier.offset(x = (-14).dp) else modifier,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (content.isNotEmpty()) {
            LemmaCopyButton(
                text = content,
                label = stringResource(R.string.common_copy),
                iconSize = 18.dp,
            )
        }
        if (onRegenerate != null) {
            IconButton(onClick = onRegenerate, modifier = Modifier.size(48.dp)) {
                Icon(
                    painter = painterResource(R.drawable.icon_refresh_cw),
                    contentDescription = stringResource(R.string.session_regenerate),
                    tint = LemmaTheme.colors.textTertiary,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
        if (hasMeta) {
            FooterMetadata(
                source = source,
                duration = duration,
                usage = usage,
                modifier = Modifier.weight(1f),
            )
        }
    }
}

@Composable
private fun FooterMetadata(
    source: MessageSource?,
    duration: String?,
    usage: String?,
    modifier: Modifier = Modifier,
) {
    Row(modifier = modifier, verticalAlignment = Alignment.CenterVertically) {
        source?.let {
            FooterNote(text = it.model)
            it.provider?.let { provider ->
                FooterNote(
                    text = "· $provider",
                    modifier = Modifier.weight(1f, fill = false).padding(start = 2.dp),
                )
            }
        }
        duration?.let {
            FooterNote(
                text = it,
                modifier = if (source != null) Modifier.padding(start = 6.dp) else Modifier,
            )
        }
        usage?.let {
            val spaced = source != null || duration != null
            FooterNote(
                text = it,
                modifier = if (spaced) Modifier.padding(start = 6.dp) else Modifier,
            )
        }
    }
}

@Composable
private fun FooterNote(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text,
        style = LemmaTheme.typography.caption,
        color = LemmaTheme.colors.textTertiary,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = modifier,
    )
}
