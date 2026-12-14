package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import com.mikepenz.markdown.compose.LocalMarkdownColors
import com.mikepenz.markdown.compose.components.markdownComponents
import com.mikepenz.markdown.compose.elements.MarkdownBlockQuote
import com.mikepenz.markdown.compose.elements.MarkdownCodeBlock
import com.mikepenz.markdown.m3.Markdown
import com.mikepenz.markdown.m3.markdownColor
import com.mikepenz.markdown.m3.markdownTypography
import com.mikepenz.markdown.model.MarkdownColors
import com.mikepenz.markdown.model.markdownPadding
import com.mikepenz.markdown.model.rememberMarkdownState
import io.github.mistvesper.lemma.theme.LemmaTheme
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.common_copy_code
import lemma.mobile.shared.generated.resources.common_open
import org.jetbrains.compose.resources.stringResource

/**
 * Renders [content] split into top-level [MarkdownChunk]s keyed by block index so streaming updates
 * only re-parse the trailing active block. Opening a code block invokes [onOpenCode] with the chunk
 * index, code text, and language.
 */
@Composable
fun LemmaMarkdown(
    content: String,
    modifier: Modifier = Modifier,
    color: Color = LemmaTheme.colors.foreground,
    style: TextStyle = LemmaTheme.typography.reading,
    onOpenCode: ((blockIndex: Int, code: String, language: String?) -> Unit)? = null,
) {
    val chunks = remember(content) { splitMarkdownChunks(content) }
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (chunk in chunks) {
            key(chunk.index) {
                MarkdownChunkView(
                    chunk = chunk,
                    color = color,
                    style = style,
                    onOpenCode = onOpenCode,
                )
            }
        }
    }
}

/** Renders one immutable [MarkdownChunk] — reusable inside virtualized `LazyColumn` views. */
@Composable
fun MarkdownChunkView(
    chunk: MarkdownChunk,
    color: Color,
    style: TextStyle,
    onOpenCode: ((blockIndex: Int, code: String, language: String?) -> Unit)? = null,
) {
    if (chunk is MarkdownChunk.CodeFence) {
        FencedCode(
            code = chunk.code,
            language = chunk.language,
            highlight = chunk.closed,
            onOpenCode =
                onOpenCode?.let { open -> { open(chunk.index, chunk.code, chunk.language) } },
        )
    } else {
        ProseChunkView(content = (chunk as MarkdownChunk.Prose).raw, color = color, style = style)
    }
}

@Composable
private fun ProseChunkView(content: String, color: Color, style: TextStyle) {
    val inlineCode = LemmaTheme.typography.small.copy(fontFamily = FontFamily.Monospace)
    val quoteColors = markdownColors(LemmaTheme.colors.mutedForeground)
    Markdown(
        markdownState = rememberMarkdownState(content, retainState = true),
        colors = markdownColors(color),
        typography =
            markdownTypography(
                h1 = LemmaTheme.typography.display,
                h2 = LemmaTheme.typography.title,
                h3 = LemmaTheme.typography.title,
                text = style,
                paragraph = style,
                quote = style.copy(color = LemmaTheme.colors.input),
                code = inlineCode,
                inlineCode = inlineCode,
                table = LemmaTheme.typography.small,
                textLink =
                    TextLinkStyles(
                        style =
                            SpanStyle(
                                color = LemmaTheme.colors.brand,
                                textDecoration = TextDecoration.Underline,
                            )
                    ),
            ),
        padding =
            markdownPadding(
                blockQuote = PaddingValues(start = 16.dp),
                blockQuoteBar = PaddingValues.Absolute(left = 1.dp, top = 2.dp, bottom = 2.dp),
            ),
        components =
            markdownComponents(
                codeBlock = {
                    MarkdownCodeBlock(content = it.content, node = it.node) { code, language, _ ->
                        FencedCode(
                            code = code,
                            language = language,
                            highlight = true,
                            onOpenCode = null,
                        )
                    }
                },
                blockQuote = {
                    CompositionLocalProvider(LocalMarkdownColors provides quoteColors) {
                        MarkdownBlockQuote(it.content, it.node, style = it.typography.quote)
                    }
                },
                table = { MarkdownTableBlock(it) },
            ),
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun markdownColors(text: Color): MarkdownColors =
    markdownColor(
        text = text,
        codeBackground = LemmaTheme.colors.muted,
        dividerColor = LemmaTheme.colors.border,
        tableBackground = Color.Transparent,
    )

@Composable
private fun FencedCode(
    code: String,
    language: String?,
    highlight: Boolean,
    onOpenCode: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier =
            modifier
                .fillMaxWidth()
                .padding(vertical = 4.dp)
                .clip(LemmaTheme.shapes.md)
                .background(LemmaTheme.colors.muted)
    ) {
        Row(
            modifier =
                Modifier.fillMaxWidth()
                    .background(LemmaTheme.colors.sidebar)
                    .padding(start = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = language?.trim().orEmpty(),
                style = LemmaTheme.typography.caption.copy(fontFamily = FontFamily.Monospace),
                color = LemmaTheme.colors.subtleForeground,
                modifier = Modifier.weight(1f),
            )
            onOpenCode?.let { open ->
                Text(
                    text = stringResource(Res.string.common_open),
                    style = LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
                    color = LemmaTheme.colors.mutedForeground,
                    modifier =
                        Modifier.minimumInteractiveComponentSize()
                            .clip(LemmaTheme.shapes.sm)
                            .clickable(role = Role.Button, onClick = open)
                            .padding(horizontal = 6.dp, vertical = 2.dp),
                )
            }
            LemmaCopyButton(text = code, label = stringResource(Res.string.common_copy_code))
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(LemmaTheme.colors.border))
        if (highlight) {
            LemmaCode(code = code, language = language, modifier = Modifier.fillMaxWidth())
        } else {
            Text(
                text = code,
                color = codeTextColor(LemmaTheme.colors.isDark),
                style = LemmaTheme.typography.small.copy(fontFamily = FontFamily.Monospace),
                softWrap = false,
                modifier =
                    Modifier.fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 12.dp, vertical = 10.dp),
            )
        }
    }
}
