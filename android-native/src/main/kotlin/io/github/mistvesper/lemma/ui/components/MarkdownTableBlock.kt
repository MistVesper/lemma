package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.mikepenz.markdown.compose.components.MarkdownComponentModel
import com.mikepenz.markdown.compose.elements.MarkdownTableBasicText
import io.github.mistvesper.lemma.theme.LemmaTheme
import org.intellij.markdown.ast.ASTNode
import org.intellij.markdown.ast.getTextInNode
import org.intellij.markdown.flavours.gfm.GFMElementTypes
import org.intellij.markdown.flavours.gfm.GFMTokenTypes

private val NUMBER = Regex("""[-+]?[$€£¥]?\d[\d,]*(\.\d+)?%?""")

private val FADE_WIDTH = 24.dp

/**
 * The markdown table in [model] inside a thin border, its header row on the static fill and thin
 * lines between rows. A table wider than the page scrolls sideways and fades into [containerColor]
 * at its end edge while more of it is hidden. Digits take tabular widths, and a column whose body
 * cells are all numbers aligns to the end.
 */
@Composable
internal fun MarkdownTableBlock(model: MarkdownComponentModel, containerColor: Color) {
    val numeric = remember(model.node, model.content) { numericColumns(model.node, model.content) }
    val rows = remember(model.node) { tableRows(model.node) }
    val scrollState = rememberScrollState()
    val style = model.typography.table.copy(fontFeatureSettings = "tnum")
    val headerStyle =
        style.copy(color = LemmaTheme.colors.textSecondary, fontWeight = FontWeight.SemiBold)
    Box(
        modifier =
            Modifier.fillMaxWidth()
                .clip(LemmaTheme.shapes.md)
                .border(1.dp, LemmaTheme.colors.border, LemmaTheme.shapes.md)
                .endFade(visible = { scrollState.canScrollForward }, containerColor)
    ) {
        MarkdownTableGrid(
            rowCount = rows.size,
            columnCount = rows.maxOf { it.size },
            modifier = Modifier.fillMaxWidth().horizontalScroll(scrollState),
        ) { row, column ->
            rows[row].getOrNull(column)?.let { cell ->
                Box(
                    modifier = if (row == 0) Modifier.semantics { heading() } else Modifier,
                    contentAlignment =
                        if (column in numeric) Alignment.CenterEnd else Alignment.CenterStart,
                ) {
                    MarkdownTableBasicText(
                        content = model.content,
                        cell = cell,
                        style = if (row == 0) headerStyle else style,
                        maxLines = Int.MAX_VALUE,
                    )
                }
            }
        }
    }
}

/** Fades the end edge of the content into [color] while [visible]. */
private fun Modifier.endFade(visible: () -> Boolean, color: Color): Modifier = drawWithContent {
    drawContent()
    if (visible()) {
        val start = size.width - FADE_WIDTH.toPx()
        drawRect(
            brush =
                Brush.horizontalGradient(
                    colors = listOf(color.copy(alpha = 0f), color),
                    startX = start,
                    endX = size.width,
                ),
            topLeft = Offset(start, 0f),
        )
    }
}

/** The cells of every row of [table], its header first. */
private fun tableRows(table: ASTNode): List<List<ASTNode>> =
    table.children
        .filter { it.type == GFMElementTypes.HEADER || it.type == GFMElementTypes.ROW }
        .map { row -> row.children.filter { it.type == GFMTokenTypes.CELL } }

/** The indexes of the columns in [table] whose body cells, ignoring empty ones, are all numbers. */
internal fun numericColumns(table: ASTNode, content: String): Set<Int> {
    val rows =
        table.children
            .filter { it.type == GFMElementTypes.ROW }
            .map { row ->
                row.children
                    .filter { it.type == GFMTokenTypes.CELL }
                    .map { it.getTextInNode(content).trim().toString() }
            }
    val columnCount = rows.maxOfOrNull { it.size } ?: 0
    return (0 until columnCount).filterTo(mutableSetOf()) { column ->
        val cells = rows.mapNotNull { it.getOrNull(column) }.filter { it.isNotEmpty() }
        cells.isNotEmpty() && cells.all(NUMBER::matches)
    }
}
