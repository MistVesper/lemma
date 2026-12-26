package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.surface.TreeRail
import io.github.mistvesper.lemma.surface.TreeRow
import io.github.mistvesper.lemma.surface.TreeRowKind
import io.github.mistvesper.lemma.theme.LemmaColorScheme
import io.github.mistvesper.lemma.theme.LemmaTheme

private val EDGE = 6.dp
private val RAIL_WIDTH = 16.dp
private val LINE_WIDTH = 1.dp
private val QUESTION_RADIUS = 4.dp
private val ANSWER_RADIUS = 3.dp
private val ANSWER_RING = 1.5.dp
private val LEAF_SIZE = 7.dp

/**
 * One [row] of the session tree, whose lines join those of its neighbors: a rail for every fork
 * above it, then the spine of its own run. A question is a dot, an answer a ring, and the leaf of
 * the shown path a completion square; the shown path is in the brand color and the rest gray.
 * Without [showLines], for a list that leaves rows out, the node stands alone at the start. A long
 * press calls [onLongClick], which names the label it edits.
 */
@Composable
internal fun TreeRowItem(
    row: TreeRow,
    title: String,
    onClick: () -> Unit,
    onLongClick: (() -> Unit)?,
    showLines: Boolean = true,
) {
    val colors = LemmaTheme.colors
    val depth = if (showLines) row.rails.size else 0
    Row(
        modifier =
            Modifier.fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(LemmaTheme.shapes.sm)
                .combinedClickable(
                    role = Role.Button,
                    onLongClickLabel =
                        stringResource(
                            if (row.label == null) R.string.session_tree_add_label
                            else R.string.session_tree_edit_label
                        ),
                    onLongClick = onLongClick,
                    onClick = onClick,
                )
                .drawBehind {
                    if (showLines) drawLines(row, colors)
                    drawNode(row, depth, colors)
                }
                .padding(start = EDGE + RAIL_WIDTH * (depth + 1), end = EDGE)
                .padding(start = 6.dp, top = 6.dp, bottom = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = title,
            style =
                if (row.kind == TreeRowKind.QUESTION) {
                    LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium)
                } else {
                    LemmaTheme.typography.small
                },
            color =
                when {
                    !row.onPath -> colors.textTertiary
                    row.kind == TreeRowKind.QUESTION -> colors.text
                    else -> colors.textSecondary
                },
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        row.label?.let {
            Text(
                text = it,
                style = LemmaTheme.typography.caption,
                color = colors.text,
                maxLines = 1,
                modifier =
                    Modifier.clip(LemmaTheme.shapes.sm)
                        .background(colors.fill)
                        .padding(horizontal = 6.dp, vertical = 1.dp),
            )
        }
    }
}

/** The middle of the rail column [depth], where the node of a row stands right of its rails. */
private fun DrawScope.railCenter(depth: Int): Float =
    (EDGE + RAIL_WIDTH * depth + RAIL_WIDTH / 2).toPx()

private fun DrawScope.drawLines(row: TreeRow, colors: LemmaColorScheme) {
    val width = LINE_WIDTH.toPx()
    val middle = center.y
    row.rails.forEachIndexed { depth, rail ->
        val x = railCenter(depth)
        if (rail != TreeRail.EMPTY) {
            drawLine(colors.outline, Offset(x, 0f), Offset(x, size.height), width)
        }
        if (rail == TreeRail.TEE) {
            drawLine(
                colors.outline,
                Offset(x, middle),
                Offset(railCenter(depth + 1), middle),
                width,
            )
        }
    }
    val x = railCenter(row.rails.size)
    val spine = if (row.onPath) colors.brand else colors.outline
    if (row.hasTopSpine) drawLine(spine, Offset(x, 0f), Offset(x, middle), width)
    if (!row.isLeaf) drawLine(spine, Offset(x, middle), Offset(x, size.height), width)
}

private fun DrawScope.drawNode(row: TreeRow, depth: Int, colors: LemmaColorScheme) {
    val node = Offset(railCenter(depth), center.y)
    val color = if (row.onPath) colors.brand else colors.textTertiary
    if (row.isLeaf && row.onPath) {
        val side = LEAF_SIZE.toPx()
        drawRect(colors.completion, node - Offset(side / 2, side / 2), Size(side, side))
    } else if (row.kind == TreeRowKind.QUESTION) {
        drawCircle(color, QUESTION_RADIUS.toPx(), node)
    } else {
        drawCircle(colors.surfaceHigh, ANSWER_RADIUS.toPx(), node)
        drawCircle(color, ANSWER_RADIUS.toPx(), node, style = Stroke(ANSWER_RING.toPx()))
    }
}
