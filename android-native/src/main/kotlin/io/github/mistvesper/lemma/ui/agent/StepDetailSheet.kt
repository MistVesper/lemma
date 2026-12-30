package io.github.mistvesper.lemma.ui.agent

import android.content.ActivityNotFoundException
import android.widget.Toast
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.surface.StepDetail
import io.github.mistvesper.lemma.surface.StepState
import io.github.mistvesper.lemma.surface.StepView
import io.github.mistvesper.lemma.surface.WebDetail
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.LemmaCode
import io.github.mistvesper.lemma.ui.components.LemmaCopyButton
import io.github.mistvesper.lemma.ui.components.MarkdownChunk
import io.github.mistvesper.lemma.ui.components.MarkdownChunkView
import io.github.mistvesper.lemma.ui.components.codeSurface
import io.github.mistvesper.lemma.ui.components.splitLineChunks
import io.github.mistvesper.lemma.ui.components.splitMarkdownChunks
import java.net.URI
import java.net.URISyntaxException
import java.util.Locale

private val ALLOWED_URI_SCHEMES = setOf("http", "https")

/**
 * A virtualized sheet showing the [detail] of [step], once it is known, under the step's verb,
 * argument, and backend or failure: chunked reasoning Markdown, line-chunked code, web results with
 * safe URI handling, or line-chunked command output. Code and output copy as a whole.
 */
@Composable
internal fun StepDetailSheet(step: StepView, detail: StepDetail?, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val uriHandler = LocalUriHandler.current
    val openFailedLabel = stringResource(R.string.failure_reason_internal)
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
                is StepDetail.Web ->
                    webItems(detail.v1, uriHandler) {
                        Toast.makeText(context, openFailedLabel, Toast.LENGTH_SHORT).show()
                    }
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
                color = LemmaTheme.colors.textSecondary,
                style = LemmaTheme.typography.reading,
                containerColor = LemmaTheme.colors.surface,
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
                modifier = Modifier.fillMaxWidth().codeSurface(),
            )
        }
    }
}

private fun LazyListScope.webItems(
    detail: WebDetail,
    uriHandler: UriHandler,
    onOpenFailed: () -> Unit,
) {
    detail.note?.let { note ->
        item(key = "note") {
            Text(
                text = note,
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.textSecondary,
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
                        if (!openUriSafely(uriHandler, source.url)) {
                            onOpenFailed()
                        }
                    }
                    .padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                text = source.title,
                style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
                color = LemmaTheme.colors.text,
            )
            Text(
                text = source.url,
                style = LemmaTheme.typography.caption.copy(fontFamily = LemmaMonoFontFamily),
                color = LemmaTheme.colors.brand,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (source.snippet.isNotEmpty()) {
                Text(
                    text = source.snippet,
                    style = LemmaTheme.typography.small,
                    color = LemmaTheme.colors.textSecondary,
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
                color = LemmaTheme.colors.textSecondary,
            )
        }
    } else {
        itemsIndexed(chunks, key = { index, _ -> index }) { _, chunk ->
            SelectionContainer {
                Text(
                    text = chunk,
                    style = LemmaTheme.typography.small.copy(fontFamily = LemmaMonoFontFamily),
                    color = if (step.isError) LemmaTheme.colors.danger else LemmaTheme.colors.text,
                    modifier = Modifier.fillMaxWidth().codeSurface().padding(12.dp),
                )
            }
        }
    }
}

/** Opens an `http` or `https` [url] via [uriHandler], returning whether a handler accepted it. */
internal fun openUriSafely(uriHandler: UriHandler, url: String): Boolean {
    if (!isAllowedWebUri(url)) return false
    return try {
        uriHandler.openUri(url)
        true
    } catch (_: ActivityNotFoundException) {
        false
    } catch (_: IllegalArgumentException) {
        false
    }
}

private fun isAllowedWebUri(url: String): Boolean =
    try {
        val uri = URI(url)
        uri.scheme?.lowercase(Locale.ROOT) in ALLOWED_URI_SCHEMES && !uri.host.isNullOrEmpty()
    } catch (_: URISyntaxException) {
        false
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
            color = LemmaTheme.colors.textSecondary,
            maxLines = 1,
            modifier =
                Modifier.clip(LemmaTheme.shapes.sm)
                    .background(LemmaTheme.colors.fill)
                    .padding(horizontal = 6.dp, vertical = 2.dp),
        )
        SelectionContainer(modifier = Modifier.weight(1f)) {
            Text(
                text = stepArgument(step).text(),
                style = stepArgumentStyle(step),
                color = LemmaTheme.colors.text,
            )
        }
        (stepFailure(step)?.text() ?: step.via)?.let {
            Text(
                text = it,
                style = LemmaTheme.typography.caption,
                color = LemmaTheme.colors.textTertiary,
                maxLines = 1,
            )
        }
    }
}
