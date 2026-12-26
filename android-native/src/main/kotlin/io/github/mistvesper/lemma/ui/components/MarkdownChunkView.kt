package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.mikepenz.markdown.compose.LocalMarkdownColors
import com.mikepenz.markdown.compose.components.markdownComponents
import com.mikepenz.markdown.compose.elements.MarkdownBlockQuote
import com.mikepenz.markdown.compose.elements.MarkdownCodeBlock
import com.mikepenz.markdown.m3.Markdown
import com.mikepenz.markdown.m3.markdownColor
import com.mikepenz.markdown.m3.markdownTypography
import com.mikepenz.markdown.model.MarkdownColors
import com.mikepenz.markdown.model.markdownPadding
import com.mikepenz.markdown.model.parseMarkdown
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import org.intellij.markdown.flavours.gfm.GFMFlavourDescriptor
import org.intellij.markdown.parser.CancellationToken
import org.intellij.markdown.parser.MarkdownParser

private val MARKDOWN_FLAVOUR = GFMFlavourDescriptor()
private val MARKDOWN_PARSER =
    MarkdownParser(MARKDOWN_FLAVOUR, cancellationToken = CancellationToken.NonCancellable)

/**
 * Renders one immutable markdown [chunk] in [color] and [style], so a virtualized list can show a
 * long reply chunk by chunk. A wide table fades into [containerColor], the surface behind the
 * chunk. Opening a code fence invokes [onOpenCode] with the chunk index, code text, and language.
 */
@Composable
fun MarkdownChunkView(
    chunk: MarkdownChunk,
    modifier: Modifier = Modifier,
    color: Color = LemmaTheme.colors.text,
    style: TextStyle = LemmaTheme.typography.reading,
    containerColor: Color = LemmaTheme.colors.canvas,
    onOpenCode: ((blockIndex: Int, code: String, language: String?) -> Unit)? = null,
) {
    if (chunk is MarkdownChunk.CodeFence) {
        FencedCode(
            code = chunk.code,
            language = chunk.language,
            highlight = chunk.closed,
            onOpenCode =
                onOpenCode?.let { open -> { open(chunk.index, chunk.code, chunk.language) } },
            modifier = modifier,
        )
    } else {
        ProseChunkView((chunk as MarkdownChunk.Prose).raw, color, style, containerColor, modifier)
    }
}

@Composable
private fun ProseChunkView(
    content: String,
    color: Color,
    style: TextStyle,
    containerColor: Color,
    modifier: Modifier = Modifier,
) {
    val inlineCode = LemmaTheme.typography.small.copy(fontFamily = LemmaMonoFontFamily)
    val heading = LemmaTheme.typography.title
    val quoteColors = markdownColors(LemmaTheme.colors.textSecondary)
    Markdown(
        state =
            remember(content) {
                parseMarkdown(content, flavour = MARKDOWN_FLAVOUR, parser = MARKDOWN_PARSER)
            },
        colors = markdownColors(color),
        typography =
            markdownTypography(
                h1 = heading.copy(fontSize = 24.sp, lineHeight = 34.sp),
                h2 = heading.copy(fontSize = 20.sp, lineHeight = 30.sp),
                h3 = heading.copy(fontSize = 18.sp, lineHeight = 26.sp),
                h4 = heading,
                h5 = heading,
                h6 = heading,
                text = style,
                paragraph = style,
                ordered = style,
                bullet = style,
                list = style,
                quote = style.copy(color = LemmaTheme.colors.outline),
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
                block = 4.dp,
                list = 4.dp,
                listItemTop = 3.dp,
                listItemBottom = 3.dp,
                listIndent = 12.dp,
                blockQuote = PaddingValues(start = 16.dp),
                blockQuoteText = PaddingValues(vertical = 6.dp),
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
                table = { MarkdownTableBlock(it, containerColor) },
            ),
        modifier =
            modifier.fillMaxWidth().padding(top = if (content.startsWith('#')) 12.dp else 0.dp),
    )
}

@Composable
private fun markdownColors(text: Color): MarkdownColors =
    markdownColor(
        text = text,
        codeBackground = LemmaTheme.colors.fill,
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
    Column(modifier = modifier.fillMaxWidth().padding(vertical = 4.dp).codeSurface()) {
        Row(
            modifier =
                Modifier.fillMaxWidth()
                    .background(LemmaTheme.colors.surfaceLow)
                    .padding(start = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = language?.trim().orEmpty(),
                style = LemmaTheme.typography.caption.copy(fontFamily = LemmaMonoFontFamily),
                color = LemmaTheme.colors.textTertiary,
                modifier = Modifier.weight(1f),
            )
            onOpenCode?.let { open ->
                Text(
                    text = stringResource(R.string.common_open),
                    style = LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
                    color = LemmaTheme.colors.textSecondary,
                    modifier =
                        Modifier.minimumInteractiveComponentSize()
                            .clip(LemmaTheme.shapes.sm)
                            .clickable(role = Role.Button, onClick = open)
                            .padding(horizontal = 6.dp, vertical = 2.dp),
                )
            }
            LemmaCopyButton(text = code, label = stringResource(R.string.common_copy_code))
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(LemmaTheme.colors.border))
        if (highlight) {
            LemmaCode(code = code, language = language, modifier = Modifier.fillMaxWidth())
        } else {
            Text(
                text = code,
                color = codeTextColor(LemmaTheme.colors.isDark),
                style = LemmaTheme.typography.small.copy(fontFamily = LemmaMonoFontFamily),
                softWrap = false,
                modifier =
                    Modifier.fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 12.dp, vertical = 10.dp),
            )
        }
    }
}
