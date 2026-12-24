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
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.surface.TurnState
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
 * thinking hint while the reply has nothing to show yet.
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
 * How [row]'s turn ended: a stop notice, the failure line of a failed turn, or the actions on the
 * reply's text with its [source], the tokens of the turn, and [onRegenerate].
 */
@Composable
internal fun ReplyOutcome(
    row: MessageRow.Outcome,
    source: String?,
    onRegenerate: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    when (val state = row.state) {
        TurnState.Aborted ->
            Text(
                text = stringResource(Res.string.agent_aborted_notice),
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.subtleForeground,
                modifier = modifier,
            )
        is TurnState.Failed -> FailureNoticeText(failureNotice(state.v1), modifier)
        TurnState.Done ->
            Column(modifier = modifier) {
                if (row.reply?.contentFiltered == true) {
                    Text(
                        text = stringResource(Res.string.session_content_filtered),
                        style = LemmaTheme.typography.small,
                        color = LemmaTheme.colors.subtleForeground,
                    )
                }
                MessageActions(
                    content = row.reply?.text.orEmpty(),
                    source = source,
                    usage = row.usage?.let { usageText(it) },
                    onRegenerate = onRegenerate,
                )
            }
        TurnState.Open,
        TurnState.Unanswered -> Unit
    }
}

@Composable
private fun MessageActions(
    content: String,
    source: String?,
    usage: String?,
    onRegenerate: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val hasButton = content.isNotEmpty() || onRegenerate != null
    if (!hasButton && source == null && usage == null) return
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
            FooterNote(
                text = it,
                modifier =
                    Modifier.weight(1f, fill = false)
                        .padding(start = if (hasButton) 4.dp else 0.dp),
            )
        }
        usage?.let { FooterNote(text = it, modifier = Modifier.padding(start = 8.dp)) }
    }
}

@Composable
private fun FooterNote(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text,
        style = LemmaTheme.typography.caption,
        color = LemmaTheme.colors.subtleForeground,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = modifier,
    )
}
