package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.core.ListDirectoriesReply
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.icon_arrow_up
import lemma.mobile.shared.generated.resources.icon_chevron_right
import lemma.mobile.shared.generated.resources.icon_folder
import lemma.mobile.shared.generated.resources.session_host_directories
import lemma.mobile.shared.generated.resources.session_no_subdirectories
import lemma.mobile.shared.generated.resources.session_parent_directory
import org.jetbrains.compose.resources.painterResource
import org.jetbrains.compose.resources.stringResource

/** The directories of [listing] below its path and the way to its parent. */
internal fun LazyListScope.hostDirectorySection(
    listing: ListDirectoriesReply,
    onBrowse: (path: String) -> Unit,
) {
    item(key = "place") {
        PlaceHeader(current = listing.current, parent = listing.parent, onBrowse = onBrowse)
    }
    if (listing.entries.isEmpty()) {
        item(key = "empty") { DirectoryNote(stringResource(Res.string.session_no_subdirectories)) }
    }
    items(listing.entries, key = { "entry:${it.path}" }) { entry ->
        Subdirectory(name = entry.name, onClick = { onBrowse(entry.path) })
    }
}

@Composable
private fun PlaceHeader(current: String?, parent: String?, onBrowse: (path: String) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(top = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            DirectorySectionTitle(stringResource(Res.string.session_host_directories))
            current?.let { DirectoryPathText(it) }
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
        DirectoryNameText(name, modifier = Modifier.weight(1f).padding(horizontal = 10.dp))
        Icon(
            painter = painterResource(Res.drawable.icon_chevron_right),
            contentDescription = null,
            tint = LemmaTheme.colors.subtleForeground,
            modifier = Modifier.size(18.dp),
        )
    }
}
