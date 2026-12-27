package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.material3.DropdownMenu
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme

@Composable
fun LemmaDropdownMenu(
    expanded: Boolean,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    DropdownMenu(
        expanded = expanded,
        onDismissRequest = onDismiss,
        modifier = modifier,
        shape = LemmaTheme.shapes.lg,
        containerColor = LemmaTheme.colors.surfaceHigh,
        border = BorderStroke(1.dp, LemmaTheme.colors.outline),
        content = content,
    )
}
