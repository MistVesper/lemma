package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureText
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.surface.TreeRow
import io.github.mistvesper.lemma.surface.TreeTitle
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.LemmaTextField

/**
 * The session tree of [rows] in a sheet titled with its [pathCount], with a search field and
 * filters above the rows, joined by the lines of [TreeRowItem] while none is left out. Tapping a
 * row calls [onSelect] while [navigable]; a long press edits its label for [onSaveLabel] while
 * [labelable], where an empty label clears it.
 */
@Composable
internal fun SessionTreeSheet(
    rows: List<TreeRow>,
    pathCount: Int,
    navigable: Boolean,
    labelable: Boolean,
    onSelect: (TreeRow) -> Unit,
    onSaveLabel: (id: String, label: String) -> Unit,
    onDismiss: () -> Unit,
) {
    var query by rememberSaveable { mutableStateOf("") }
    var filter by rememberSaveable { mutableStateOf(TreeFilter.All) }
    var editingId by rememberSaveable { mutableStateOf<String?>(null) }
    val titles = rows.map { it.title.uiText().text() }
    val needle = query.trim()
    val showLines = filter == TreeFilter.All && needle.isEmpty()
    val visible = rows.zip(titles).filter { (row, title) -> filter.shows(row, title, needle) }

    LemmaBottomSheet(
        onDismiss = onDismiss,
        title = pluralStringResource(R.plurals.session_tree_button, pathCount, pathCount),
    ) {
        Text(
            text = stringResource(R.string.session_tree_hint_touch),
            style = LemmaTheme.typography.caption,
            color = LemmaTheme.colors.textTertiary,
        )
        Spacer(modifier = Modifier.height(8.dp))
        LemmaTextField(
            value = query,
            onValueChange = { query = it },
            placeholder = stringResource(R.string.session_tree_search_placeholder),
            leadingIcon = R.drawable.icon_search,
        )
        Row(
            modifier = Modifier.padding(vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            TreeFilter.entries.forEach {
                FilterChip(
                    text = stringResource(it.label),
                    selected = it == filter,
                    onClick = { filter = it },
                )
            }
        }
        if (visible.isEmpty()) {
            Text(
                text = stringResource(R.string.session_tree_empty),
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.textSecondary,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth().padding(vertical = 32.dp),
            )
        } else {
            LazyColumn(modifier = Modifier.weight(1f, fill = false)) {
                items(visible, key = { (row) -> row.id }) { (row, title) ->
                    TreeRowItem(
                        row = row,
                        title = title,
                        onClick = { if (navigable) onSelect(row) },
                        onLongClick = { editingId = row.id }.takeIf { labelable },
                        showLines = showLines,
                    )
                }
            }
        }
    }

    rows
        .firstOrNull { it.id == editingId }
        ?.let { row ->
            TreeLabelDialog(
                label = row.label,
                onSave = { label ->
                    onSaveLabel(row.id, label)
                    editingId = null
                },
                onDismiss = { editingId = null },
            )
        }
}

private fun TreeTitle.uiText(): UiText =
    when (this) {
        is TreeTitle.Text -> UiText.Raw(plainTreeTitle(v1))
        is TreeTitle.Failed -> failureText(ClientFailure.Answered(v1))
    }

@Composable
private fun FilterChip(text: String, selected: Boolean, onClick: () -> Unit) {
    Text(
        text = text,
        style =
            if (selected) {
                LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium)
            } else {
                LemmaTheme.typography.caption
            },
        color = if (selected) LemmaTheme.colors.text else LemmaTheme.colors.textSecondary,
        modifier =
            Modifier.clip(LemmaTheme.shapes.sm)
                .background(if (selected) LemmaTheme.colors.selected else Color.Transparent)
                .selectable(selected = selected, onClick = onClick, role = Role.Tab)
                .padding(horizontal = 10.dp, vertical = 4.dp),
    )
}
