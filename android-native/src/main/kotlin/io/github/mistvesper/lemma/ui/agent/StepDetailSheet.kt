package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.surface.StepDetail
import io.github.mistvesper.lemma.surface.StepState
import io.github.mistvesper.lemma.surface.StepView
import io.github.mistvesper.lemma.surface.WebDetail
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.LemmaCode
import io.github.mistvesper.lemma.ui.components.LemmaCopyButton
import io.github.mistvesper.lemma.ui.components.MarkdownChunk
import io.github.mistvesper.lemma.ui.components.MarkdownChunkView
import io.github.mistvesper.lemma.ui.components.splitLineChunks
import io.github.mistvesper.lemma.ui.components.splitMarkdownChunks

/**
 * A virtualized sheet showing the [detail] of [step], once it is known, under the step's verb,
 * argument, and backend or failure: chunked reasoning Markdown, line-chunked code, web results with
 * safe URI handling, or line-chunked command output. Code and output copy as a whole.
 */
@Composable
internal fun StepDetailSheet(step: StepView, detail: StepDetail?, onDismiss: () -> Unit) {
    val uriHandler = LocalUriHandler.current
    val proseChunks =
        remember(detail) {
            if (detail is StepDetail.Prose) splitMarkdownChunks(detail.v1) else emptyList()
        }
    val lineChunks =
        remember(detail) {
            when (detail) {
                is StepDetail.Code -> splitLineChunks(detail.v1.code)
                is StepDetail.Output -> splitLineChunks(detail.v1)
                is StepDetail.Prose,
                is StepDetail.Web,
                null -> emptyList()
            }
        }
    LemmaBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.agent_step_details)) {
        StepHeader(step)
        Spacer(modifier = Modifier.height(12.dp))
        when (detail) {
            is StepDetail.Code ->
                DetailCopyRow(detail.v1.code, stringResource(R.string.common_copy_code))
            is StepDetail.Output ->
                if (detail.v1.isNotEmpty()) {
                    DetailCopyRow(detail.v1, stringResource(R.string.common_copy))
                }
            is StepDetail.Prose,
            is StepDetail.Web,
            null -> Unit
        }
        LazyColumn(
            modifier = Modifier.weight(1f, fill = false).fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            when (detail) {
                is StepDetail.Prose -> proseItems(proseChunks)
                is StepDetail.Code -> codeItems(lineChunks, detail.v1.language)
                is StepDetail.Web -> webItems(detail.v1, uriHandler)
                is StepDetail.Output -> outputItems(step, detail.v1, lineChunks)
                null -> Unit
            }
        }
    }
}

@Composable
private fun DetailCopyRow(text: String, label: String) {
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
        LemmaCopyButton(text = text, label = label, iconSize = 14.dp)
    }
}

private fun LazyListScope.proseItems(chunks: List<MarkdownChunk>) {
    items(chunks, key = { it.index }) { chunk ->
        SelectionContainer {
            MarkdownChunkView(
                chunk = chunk,
                color = LemmaTheme.colors.mutedForeground,
                style = LemmaTheme.typography.reading,
            )
        }
    }
}

private fun LazyListScope.codeItems(chunks: List<String>, language: String?) {
    itemsIndexed(chunks, key = { index, _ -> index }) { _, chunk ->
        SelectionContainer {
            LemmaCode(
                code = chunk,
                language = language,
                modifier =
                    Modifier.fillMaxWidth()
                        .clip(LemmaTheme.shapes.md)
                        .background(LemmaTheme.colors.muted),
            )
        }
    }
}

private fun LazyListScope.webItems(detail: WebDetail, uriHandler: UriHandler) {
    detail.note?.let { note ->
        item(key = "note") {
            Text(
                text = note,
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.mutedForeground,
            )
        }
    }
    itemsIndexed(detail.sources, key = { index, _ -> "source-$index" }) { _, source ->
        Column(
            modifier =
                Modifier.fillMaxWidth()
                    .clip(LemmaTheme.shapes.md)
                    .border(1.dp, LemmaTheme.colors.border, LemmaTheme.shapes.md)
                    .clickable(enabled = source.url.isNotEmpty()) {
                        openUriSafely(uriHandler, source.url)
                    }
                    .padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                text = source.title,
                style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
                color = LemmaTheme.colors.foreground,
            )
            Text(
                text = source.url,
                style = LemmaTheme.typography.caption.copy(fontFamily = FontFamily.Monospace),
                color = LemmaTheme.colors.brand,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (source.snippet.isNotEmpty()) {
                Text(
                    text = source.snippet,
                    style = LemmaTheme.typography.small,
                    color = LemmaTheme.colors.mutedForeground,
                )
            }
        }
    }
}

private fun LazyListScope.outputItems(step: StepView, fullText: String, chunks: List<String>) {
    if (step.state == StepState.RUNNING && fullText.isEmpty()) {
        item(key = "waiting") {
            Text(
                text = stringResource(R.string.agent_tool_call_waiting),
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.mutedForeground,
            )
        }
    } else {
        itemsIndexed(chunks, key = { index, _ -> index }) { _, chunk ->
            SelectionContainer {
                Text(
                    text = chunk,
                    style = LemmaTheme.typography.small.copy(fontFamily = FontFamily.Monospace),
                    color =
                        if (step.isError) LemmaTheme.colors.destructive
                        else LemmaTheme.colors.foreground,
                    modifier =
                        Modifier.fillMaxWidth()
                            .clip(LemmaTheme.shapes.md)
                            .border(1.dp, LemmaTheme.colors.border, LemmaTheme.shapes.md)
                            .background(LemmaTheme.colors.muted)
                            .padding(12.dp),
                )
            }
        }
    }
}

/** Opens [url] via [uriHandler], ignoring malformed URIs or missing Android handlers. */
internal fun openUriSafely(uriHandler: UriHandler, url: String) {
    runCatching { uriHandler.openUri(url) }
}

@Composable
private fun StepHeader(step: StepView) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            text = stepVerb(step.label).text(),
            style = LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
            color = LemmaTheme.colors.mutedForeground,
            maxLines = 1,
            modifier =
                Modifier.clip(LemmaTheme.shapes.sm)
                    .background(LemmaTheme.colors.muted)
                    .padding(horizontal = 6.dp, vertical = 2.dp),
        )
        SelectionContainer(modifier = Modifier.weight(1f)) {
            Text(
                text = stepArgument(step).text(),
                style = stepArgumentStyle(step),
                color = LemmaTheme.colors.foreground,
            )
        }
        (stepFailure(step)?.text() ?: step.via)?.let {
            Text(
                text = it,
                style = LemmaTheme.typography.caption,
                color = LemmaTheme.colors.subtleForeground,
                maxLines = 1,
            )
        }
    }
}
