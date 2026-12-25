package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.core.Workspace
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.ErrorLine
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaTextField
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.icon_check
import lemma.mobile.shared.generated.resources.icon_folder
import lemma.mobile.shared.generated.resources.icon_trash_2
import lemma.mobile.shared.generated.resources.session_create_workspace
import lemma.mobile.shared.generated.resources.session_delete_workspace
import lemma.mobile.shared.generated.resources.session_new_workspace_placeholder
import lemma.mobile.shared.generated.resources.session_no_workspaces
import lemma.mobile.shared.generated.resources.session_workspaces
import org.jetbrains.compose.resources.painterResource
import org.jetbrains.compose.resources.stringResource

/**
 * The workspaces of [directories], each put to use or out of it with a tap and deleted through
 * [onDelete], below a row that creates another one.
 */
internal fun LazyListScope.workspaceSection(
    directories: SessionDirectories,
    onDelete: (Workspace) -> Unit,
) {
    item(key = "workspaces") {
        DirectorySectionTitle(
            text = stringResource(Res.string.session_workspaces),
            modifier = Modifier.padding(top = 16.dp, bottom = 8.dp),
        )
    }
    item(key = "new-workspace") {
        NewWorkspace(
            name = directories.newWorkspaceName,
            onNameChange = { directories.newWorkspaceName = it },
            error = directories.newWorkspaceError,
            creating = directories.creatingWorkspace,
            onCreate = directories::createWorkspace,
        )
    }
    val workspaces = directories.workspaces ?: return
    if (workspaces.isEmpty()) {
        item(key = "no-workspaces") {
            DirectoryNote(stringResource(Res.string.session_no_workspaces))
        }
    }
    items(workspaces, key = { "workspace:${it.path}" }) { workspace ->
        WorkspaceRow(
            name = workspace.name,
            selected = workspace.path in directories.bound.orEmpty(),
            onSelectedChange = { selected ->
                if (selected) directories.add(workspace.path)
                else directories.remove(workspace.path)
            },
            onDelete = { onDelete(workspace) },
        )
    }
}

@Composable
private fun NewWorkspace(
    name: String,
    onNameChange: (String) -> Unit,
    error: UiText?,
    creating: Boolean,
    onCreate: () -> Unit,
) {
    Column(
        modifier = Modifier.padding(bottom = 4.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            LemmaTextField(
                value = name,
                onValueChange = onNameChange,
                placeholder = stringResource(Res.string.session_new_workspace_placeholder),
                modifier = Modifier.weight(1f),
            )
            LemmaButton(
                text = stringResource(Res.string.session_create_workspace),
                onClick = onCreate,
                enabled = !creating,
            )
        }
        ErrorLine(error)
    }
}

@Composable
private fun WorkspaceRow(
    name: String,
    selected: Boolean,
    onSelectedChange: (Boolean) -> Unit,
    onDelete: () -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Row(
            modifier =
                Modifier.weight(1f)
                    .heightIn(min = 48.dp)
                    .clip(LemmaTheme.shapes.md)
                    .toggleable(
                        value = selected,
                        role = Role.Checkbox,
                        onValueChange = onSelectedChange,
                    ),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painter = painterResource(Res.drawable.icon_folder),
                contentDescription = null,
                tint = LemmaTheme.colors.mutedForeground,
                modifier = Modifier.size(18.dp),
            )
            DirectoryNameText(name, modifier = Modifier.weight(1f).padding(horizontal = 10.dp))
            if (selected) {
                Icon(
                    painter = painterResource(Res.drawable.icon_check),
                    contentDescription = null,
                    tint = LemmaTheme.colors.primary,
                    modifier = Modifier.size(20.dp),
                )
            }
        }
        LemmaIconButton(
            icon = Res.drawable.icon_trash_2,
            contentDescription = stringResource(Res.string.session_delete_workspace, name),
            onClick = onDelete,
            tint = LemmaTheme.colors.mutedForeground,
        )
    }
}
