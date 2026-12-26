package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.CollectionInfo
import androidx.compose.ui.semantics.CollectionItemInfo
import androidx.compose.ui.semantics.collectionInfo
import androidx.compose.ui.semantics.collectionItemInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme

private val MIN_COLUMN_WIDTH = 56.dp
private val MAX_COLUMN_WIDTH = 240.dp

/**
 * A table of [rowCount] by [columnCount] cells, whose first row is the header. Every column takes
 * the width of its widest [cell] up to a limit where text wraps, and the columns widen to fill the
 * minimum width of the table.
 */
@Composable
internal fun MarkdownTableGrid(
    rowCount: Int,
    columnCount: Int,
    modifier: Modifier = Modifier,
    cell: @Composable (row: Int, column: Int) -> Unit,
) {
    Layout(
        contents =
            listOf(
                { Box(Modifier.background(LemmaTheme.colors.fill)) },
                { repeat(rowCount - 1) { Box(Modifier.background(LemmaTheme.colors.border)) } },
                {
                    repeat(rowCount * columnCount) { index ->
                        val row = index / columnCount
                        val column = index % columnCount
                        Box(
                            propagateMinConstraints = true,
                            modifier =
                                Modifier.semantics {
                                        collectionItemInfo = CollectionItemInfo(row, 1, column, 1)
                                    }
                                    .padding(horizontal = 12.dp, vertical = 8.dp),
                        ) {
                            cell(row, column)
                        }
                    }
                },
            ),
        modifier = modifier.semantics { collectionInfo = CollectionInfo(rowCount, columnCount) },
    ) { (headers, dividers, cells), constraints ->
        val widths =
            columnWidths(
                natural =
                    cells
                        .map { it.maxIntrinsicWidth(Constraints.Infinity) }
                        .chunked(columnCount)
                        .reduce { widest, row -> widest.zip(row, ::maxOf) },
                limits = MIN_COLUMN_WIDTH.roundToPx()..MAX_COLUMN_WIDTH.roundToPx(),
                minTotal = constraints.minWidth,
            )
        val rows =
            cells
                .mapIndexed { index, measurable ->
                    measurable.measure(Constraints.fixedWidth(widths[index % columnCount]))
                }
                .chunked(columnCount)
        val heights = rows.map { row -> row.maxOf { it.height } }
        val width = widths.sum()
        val line = 1.dp.roundToPx()
        val header = headers.single().measure(Constraints.fixed(width, heights.first()))
        val lines = dividers.map { it.measure(Constraints.fixed(width, line)) }
        layout(width, heights.sum() + line * lines.size) {
            header.place(0, 0)
            var top = 0
            rows.forEachIndexed { index, row ->
                if (index > 0) {
                    lines[index - 1].place(0, top)
                    top += line
                }
                var start = 0
                row.forEachIndexed { column, placeable ->
                    placeable.placeRelative(start, top + (heights[index] - placeable.height) / 2)
                    start += widths[column]
                }
                top += heights[index]
            }
        }
    }
}

/**
 * The widths of columns whose widest cells take [natural] widths, each kept within [limits]. While
 * they add up to less than [minTotal], the columns cut short share the rest, or else all do.
 */
internal fun columnWidths(natural: List<Int>, limits: IntRange, minTotal: Int): List<Int> {
    val fitted = natural.map { it.coerceIn(limits) }
    val spare = minTotal - fitted.sum()
    if (spare <= 0) return fitted
    val cut = natural.zip(fitted) { wanted, width -> (wanted - width).coerceAtLeast(0) }
    val shares = if (cut.any { it > 0 }) cut else fitted
    val total = shares.sum()
    var given = 0
    var counted = 0
    return fitted.mapIndexed { index, width ->
        counted += shares[index]
        val extra = (spare.toLong() * counted / total).toInt() - given
        given += extra
        width + extra
    }
}
