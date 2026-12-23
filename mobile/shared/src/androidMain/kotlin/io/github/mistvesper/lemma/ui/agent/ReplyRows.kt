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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.client.ClientFailure
import io.github.mistvesper.lemma.core.Failure
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaCopyButton
import io.github.mistvesper.lemma.ui.components.MarkdownChunkView
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.agent_aborted_notice
import lemma.mobile.shared.generated.resources.common_copy
import lemma.mobile.shared.generated.resources.icon_refresh_cw
import lemma.mobile.shared.generated.resources.session_content_filtered
import lemma.mobile.shared.generated.resources.session_regenerate
import org.jetbrains.compose.resources.painterResource
import org.jetbrains.compose.resources.stringResource

/**
 * The timeline of the steps [row]'s reply took, whose steps open with [onOpenStep], and the
 * thinking hint while its final step has nothing to show yet.
 */
@Composable
internal fun ReplySteps(
    row: MessageRow.Steps,
    onOpenStep: (TurnStep) -> Unit,
    modifier: Modifier = Modifier,
) {
    val reply = row.reply
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (reply.steps.isNotEmpty()) StepTimeline(reply.steps, reply.key, onOpenStep)
        if (reply.pending) ThinkingLoader()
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
 * How [row]'s reply ended: a stop notice, the failure line of a failed reply, or the actions on its
 * text with its [source] and, for the latest reply, [onRegenerate].
 */
@Composable
internal fun ReplyOutcome(
    row: MessageRow.Outcome,
    source: String?,
    onRegenerate: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val closed = row.closed
    when (closed.status) {
        MessageStatus.ABORTED ->
            Text(
                text = stringResource(Res.string.agent_aborted_notice),
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.subtleForeground,
                modifier = modifier,
            )
        MessageStatus.ERROR ->
            FailureNoticeText(
                failureNotice(
                    ClientFailure.Answered(closed.failure ?: Failure(FailureReason.Internal, ""))
                ),
                modifier,
            )
        else ->
            Column(modifier = modifier) {
                if (closed.contentFiltered) {
                    Text(
                        text = stringResource(Res.string.session_content_filtered),
                        style = LemmaTheme.typography.small,
                        color = LemmaTheme.colors.subtleForeground,
                    )
                }
                MessageActions(closed.content, source, onRegenerate)
            }
    }
}

@Composable
private fun MessageActions(
    content: String,
    source: String?,
    onRegenerate: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val hasButton = content.isNotEmpty() || onRegenerate != null
    if (!hasButton && source == null) return
    Row(
        modifier = if (hasButton) modifier.offset(x = (-14).dp) else modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (hasButton) 2.dp else 0.dp),
    ) {
        if (content.isNotEmpty()) {
            LemmaCopyButton(
                text = content,
                label = stringResource(Res.string.common_copy),
                iconSize = 18.dp,
            )
        }
        if (onRegenerate != null) {
            IconButton(onClick = onRegenerate, modifier = Modifier.size(48.dp)) {
                Icon(
                    painter = painterResource(Res.drawable.icon_refresh_cw),
                    contentDescription = stringResource(Res.string.session_regenerate),
                    tint = LemmaTheme.colors.subtleForeground,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
        source?.let {
            Text(
                text = it,
                style = LemmaTheme.typography.caption,
                color = LemmaTheme.colors.subtleForeground,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = if (hasButton) Modifier.padding(start = 4.dp) else Modifier,
            )
        }
    }
}
