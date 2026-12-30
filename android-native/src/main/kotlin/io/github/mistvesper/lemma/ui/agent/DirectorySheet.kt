package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ListDirectoriesReply
import io.github.mistvesper.lemma.core.Workspace
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaConfirmDialog
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSnackbarHost

/**
 * A sheet of the bound [directories], each removable, above the workspaces and the place of the
 * host the user adds more from, where a bound workspace shows among the workspaces alone; without
 * [enabled] only the bound ones show. Until the bound ones are known, nothing shows that could
 * change them. The place is left out on a host that lets the app browse nothing. Failures of
 * [snackbar] show at the bottom.
 */
@Composable
internal fun DirectorySheet(
    directories: SessionDirectories,
    enabled: Boolean,
    snackbar: SnackbarHostState,
    onDismiss: () -> Unit,
) {
    val boundPaths =
        when (val bound = directories.bound) {
            BoundDirectories.Unknown -> null
            is BoundDirectories.Known -> bound.paths
        }
    val canMutate = enabled && boundPaths != null
    val workspaces = directories.workspaces
    val hostListing = directories.listing?.takeIf { canMutate && it.isBrowsable }
    var deletingName by rememberSaveable { mutableStateOf<String?>(null) }
    SideEffect(Unit) { directories.load() }
    LemmaBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.session_directories),
    ) {
        LazyColumn(modifier = Modifier.weight(1f, fill = false)) {
            boundPaths?.let { paths ->
                boundDirectories(
                    paths,
                    workspaces,
                    enabled,
                    directories::remove,
                    directories::clear,
                )
                if (enabled) {
                    workspaceSection(directories, paths, onDelete = { deletingName = it.name })
                }
            }
            hostListing?.let { hostDirectorySection(it, directories::browse) }
        }
        hostListing?.current?.let { current ->
            Spacer(modifier = Modifier.height(12.dp))
            LemmaButton(
                text = stringResource(R.string.session_add_current_directory),
                onClick = { directories.add(current) },
                modifier = Modifier.fillMaxWidth(),
                enabled = current !in boundPaths.orEmpty(),
            )
        }
        LemmaSnackbarHost(snackbar, contentColor = LemmaTheme.colors.danger)
    }
    workspaces
        ?.find { canMutate && it.name == deletingName }
        ?.let { workspace ->
            LemmaConfirmDialog(
                title = stringResource(R.string.session_delete_workspace_title, workspace.name),
                description = stringResource(R.string.session_delete_workspace_description),
                confirmLabel = stringResource(R.string.common_delete),
                dismissLabel = stringResource(R.string.common_cancel),
                destructive = true,
                onConfirm = {
                    deletingName = null
                    directories.deleteWorkspace(workspace)
                },
                onDismiss = { deletingName = null },
            )
        }
}

/** Whether the host lets the app list any directory, which local Android does not. */
private val ListDirectoriesReply.isBrowsable: Boolean
    get() = current != null || entries.isNotEmpty()

/**
 * The directories in [bound], a workspace by its name alone and one of the host with its path; none
 * shows its path until [workspaces] are known. While [enabled], known workspaces are left out,
 * since their own section shows them.
 */
private fun LazyListScope.boundDirectories(
    bound: List<String>,
    workspaces: List<Workspace>?,
    enabled: Boolean,
    onRemove: (path: String) -> Unit,
    onClear: () -> Unit,
) {
    if (bound.isEmpty()) {
        item(key = "default") {
            DirectoryNote(stringResource(R.string.sidebar_default_workspace))
        }
        return
    }
    val listed =
        if (enabled) bound.filter { path -> workspaces.orEmpty().none { it.path == path } }
        else bound
    items(listed, key = { "bound:$it" }) { path ->
        val workspace = workspaces?.find { it.path == path }
        BoundDirectory(
            name = workspace?.name ?: directoryName(path),
            hostPath = path.takeIf { workspaces != null && workspace == null },
            enabled = enabled,
            onRemove = { onRemove(path) },
        )
    }
    item(key = "clear") {
        LemmaButton(
            text = stringResource(R.string.session_clear_directories),
            onClick = onClear,
            modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            variant = LemmaButtonVariant.Secondary,
            enabled = enabled,
        )
    }
}

@Composable
private fun BoundDirectory(
    name: String,
    hostPath: String?,
    enabled: Boolean,
    onRemove: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            DirectoryNameText(name)
            hostPath?.let { DirectoryPathText(it) }
        }
        LemmaIconButton(
            icon = R.drawable.icon_x,
            contentDescription = stringResource(R.string.session_remove_directory, name),
            onClick = onRemove,
            enabled = enabled,
            tint = LemmaTheme.colors.textSecondary,
        )
    }
}
