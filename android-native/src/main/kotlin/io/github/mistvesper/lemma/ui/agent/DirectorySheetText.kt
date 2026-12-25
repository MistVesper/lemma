package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme

/** The heading of a section of the directory sheet. */
@Composable
internal fun DirectorySectionTitle(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text,
        style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
        color = LemmaTheme.colors.foreground,
        modifier = modifier.semantics { heading() },
    )
}

/** What a section of the directory sheet shows in place of its directories. */
@Composable
internal fun DirectoryNote(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text,
        style = LemmaTheme.typography.body,
        color = LemmaTheme.colors.mutedForeground,
        modifier = modifier.padding(vertical = 8.dp),
    )
}

/** The name of a directory, or of a workspace. */
@Composable
internal fun DirectoryNameText(name: String, modifier: Modifier = Modifier) {
    Text(
        text = name,
        style = LemmaTheme.typography.body,
        color = LemmaTheme.colors.foreground,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = modifier,
    )
}

/** The absolute [path] of a directory of the host, cut at its start when too long. */
@Composable
internal fun DirectoryPathText(path: String, modifier: Modifier = Modifier) {
    Text(
        text = path,
        style = LemmaTheme.typography.caption,
        color = LemmaTheme.colors.subtleForeground,
        maxLines = 1,
        overflow = TextOverflow.StartEllipsis,
        modifier = modifier,
    )
}
