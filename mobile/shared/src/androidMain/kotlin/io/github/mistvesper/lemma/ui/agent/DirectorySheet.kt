package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.core.ListDirectoriesReply
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSnackbarHost
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.icon_arrow_up
import lemma.mobile.shared.generated.resources.icon_chevron_right
import lemma.mobile.shared.generated.resources.icon_folder
import lemma.mobile.shared.generated.resources.icon_x
import lemma.mobile.shared.generated.resources.session_add_current_directory
import lemma.mobile.shared.generated.resources.session_add_directory
import lemma.mobile.shared.generated.resources.session_clear_directories
import lemma.mobile.shared.generated.resources.session_directories
import lemma.mobile.shared.generated.resources.session_no_subdirectories
import lemma.mobile.shared.generated.resources.session_parent_directory
import lemma.mobile.shared.generated.resources.session_remove_directory
import lemma.mobile.shared.generated.resources.sidebar_default_workspace
import org.jetbrains.compose.resources.painterResource
import org.jetbrains.compose.resources.stringResource

/**
 * A sheet of the bound [directories], each removable, above the place of the host the user walks
 * through to add another one; without [enabled] the user only looks. Failures of [snackbar] show at
 * its bottom.
 */
@Composable
internal fun DirectorySheet(
    directories: SessionDirectories,
    enabled: Boolean,
    snackbar: SnackbarHostState,
    onDismiss: () -> Unit,
) {
    val bound = directories.bound.orEmpty()
    val listing = directories.listing
    SideEffect(Unit) { directories.browse(directories.listing?.current) }
    LemmaBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(Res.string.session_directories),
    ) {
        LazyColumn(modifier = Modifier.weight(1f, fill = false)) {
            boundDirectories(bound, enabled, directories::remove, directories::clear)
            listing?.let { place(it, directories::browse) }
        }
        listing?.current?.let { current ->
            Spacer(modifier = Modifier.height(12.dp))
            LemmaButton(
                text = stringResource(Res.string.session_add_current_directory),
                onClick = { directories.add(current) },
                modifier = Modifier.fillMaxWidth(),
                enabled = enabled && current !in bound,
            )
        }
        LemmaSnackbarHost(snackbar, contentColor = LemmaTheme.colors.destructive)
    }
}

private fun LazyListScope.boundDirectories(
    bound: List<String>,
    enabled: Boolean,
    onRemove: (path: String) -> Unit,
    onClear: () -> Unit,
) {
    if (bound.isEmpty()) {
        item(key = "default") { Note(stringResource(Res.string.sidebar_default_workspace)) }
        return
    }
    items(bound, key = { "bound:$it" }) { path ->
        BoundDirectory(path = path, enabled = enabled, onRemove = { onRemove(path) })
    }
    item(key = "clear") {
        LemmaButton(
            text = stringResource(Res.string.session_clear_directories),
            onClick = onClear,
            modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            variant = LemmaButtonVariant.Secondary,
            enabled = enabled,
        )
    }
}

/** The directories of [listing] below its path and the way to its parent. */
private fun LazyListScope.place(listing: ListDirectoriesReply, onBrowse: (path: String) -> Unit) {
    item(key = "place") {
        PlaceHeader(current = listing.current, parent = listing.parent, onBrowse = onBrowse)
    }
    if (listing.entries.isEmpty()) {
        item(key = "empty") { Note(stringResource(Res.string.session_no_subdirectories)) }
    }
    items(listing.entries, key = { "entry:${it.path}" }) { entry ->
        Subdirectory(name = entry.name, onClick = { onBrowse(entry.path) })
    }
}

@Composable
private fun BoundDirectory(path: String, enabled: Boolean, onRemove: () -> Unit) {
    val name = directoryName(path)
    Row(
        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = name,
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.foreground,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            PathText(path)
        }
        LemmaIconButton(
            icon = Res.drawable.icon_x,
            contentDescription = stringResource(Res.string.session_remove_directory, name),
            onClick = onRemove,
            enabled = enabled,
            tint = LemmaTheme.colors.mutedForeground,
        )
    }
}

@Composable
private fun PlaceHeader(current: String?, parent: String?, onBrowse: (path: String) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(top = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = stringResource(Res.string.session_add_directory),
                style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
                color = LemmaTheme.colors.foreground,
            )
            current?.let { PathText(it) }
        }
        parent?.let {
            LemmaIconButton(
                icon = Res.drawable.icon_arrow_up,
                contentDescription = stringResource(Res.string.session_parent_directory),
                onClick = { onBrowse(it) },
            )
        }
    }
}

@Composable
private fun Subdirectory(name: String, onClick: () -> Unit) {
    Row(
        modifier =
            Modifier.fillMaxWidth()
                .heightIn(min = 44.dp)
                .clip(LemmaTheme.shapes.md)
                .clickable(role = Role.Button, onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painter = painterResource(Res.drawable.icon_folder),
            contentDescription = null,
            tint = LemmaTheme.colors.mutedForeground,
            modifier = Modifier.size(18.dp),
        )
        Text(
            text = name,
            style = LemmaTheme.typography.body,
            color = LemmaTheme.colors.foreground,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).padding(horizontal = 10.dp),
        )
        Icon(
            painter = painterResource(Res.drawable.icon_chevron_right),
            contentDescription = null,
            tint = LemmaTheme.colors.subtleForeground,
            modifier = Modifier.size(18.dp),
        )
    }
}

@Composable
private fun PathText(path: String) {
    Text(
        text = path,
        style = LemmaTheme.typography.caption,
        color = LemmaTheme.colors.subtleForeground,
        maxLines = 1,
        overflow = TextOverflow.StartEllipsis,
    )
}

@Composable
private fun Note(text: String) {
    Text(
        text = text,
        style = LemmaTheme.typography.body,
        color = LemmaTheme.colors.mutedForeground,
        modifier = Modifier.padding(vertical = 8.dp),
    )
}
