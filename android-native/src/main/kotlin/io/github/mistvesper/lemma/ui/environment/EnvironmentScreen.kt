package io.github.mistvesper.lemma.ui.environment

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.navigationevent.NavigationEventInfo
import androidx.navigationevent.compose.NavigationBackHandler
import androidx.navigationevent.compose.rememberNavigationEventState
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaConfirmDialog
import io.github.mistvesper.lemma.ui.components.LemmaSnackbarHost
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.LoadFailure
import io.github.mistvesper.lemma.ui.components.SaveBar
import io.github.mistvesper.lemma.ui.components.pageInsets

/**
 * The page of the environment of the commands the tools run, with a save bar while it is edited.
 * Leaving the page with unsaved edits asks to discard them first.
 */
@Composable
internal fun EnvironmentScreen(
    viewModel: EnvironmentViewModel,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val snackbar = remember { SnackbarHostState() }
    var confirmingDiscard by rememberSaveable { mutableStateOf(false) }
    val bodyInsets = if (viewModel.dirty) Modifier else Modifier.navigationBarsPadding()
    SavedSnackbar(viewModel.justSaved, snackbar, viewModel::dismissSaved)

    NavigationBackHandler(
        state = rememberNavigationEventState(NavigationEventInfo.None),
        isBackEnabled = viewModel.dirty,
        onBackCompleted = { confirmingDiscard = true },
    )

    Column(
        modifier = modifier.fillMaxSize().background(LemmaTheme.colors.surfaceLow).pageInsets()
    ) {
        LemmaTopBar(
            title = stringResource(R.string.settings_environment),
            onBack = { if (viewModel.dirty) confirmingDiscard = true else onBack() },
        )
        FailureNoticeText(
            viewModel.actionError,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
        )
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            when (val state = viewModel.state) {
                EnvironmentState.Loading ->
                    CircularProgressIndicator(
                        color = LemmaTheme.colors.brand,
                        modifier = Modifier.align(Alignment.Center),
                    )
                is EnvironmentState.Error ->
                    LoadFailure(
                        notice = state.notice,
                        onRetry = viewModel::retry,
                        modifier = Modifier.padding(24.dp),
                    )
                is EnvironmentState.Ready ->
                    Column(
                        modifier =
                            Modifier.fillMaxSize()
                                .verticalScroll(rememberScrollState())
                                .then(bodyInsets)
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalArrangement = Arrangement.spacedBy(24.dp),
                    ) {
                        Text(
                            text = stringResource(R.string.environment_description),
                            style = LemmaTheme.typography.body,
                            color = LemmaTheme.colors.textSecondary,
                        )
                        ShellSection(
                            available = state.saved.availableShells,
                            shell = viewModel.shell,
                            error = viewModel.shellError,
                            enabled = !viewModel.saving,
                            onSelect = viewModel::selectShell,
                        )
                        PathSection(
                            paths = viewModel.paths,
                            enabled = !viewModel.saving,
                            onAdd = viewModel::addPath,
                            onPathChange = viewModel::changePath,
                            onRemove = viewModel::removePath,
                        )
                        VariableSection(
                            variables = viewModel.variables,
                            enabled = !viewModel.saving,
                            onAdd = viewModel::addVariable,
                            onKeyChange = viewModel::changeVariableKey,
                            onValueChange = viewModel::changeVariableValue,
                            onRemove = viewModel::removeVariable,
                        )
                    }
            }
            LemmaSnackbarHost(
                snackbar = snackbar,
                contentColor = LemmaTheme.colors.text,
                modifier = Modifier.align(Alignment.BottomCenter).then(bodyInsets),
            )
        }
        if (viewModel.dirty) {
            SaveBar(
                message = stringResource(R.string.provider_unsaved_changes),
                busy = viewModel.saving,
                onSave = viewModel::save,
                onCancel = viewModel::discardEdits,
                modifier = Modifier.navigationBarsPadding(),
            )
        }
    }

    if (confirmingDiscard) {
        LemmaConfirmDialog(
            title = stringResource(R.string.provider_discard_title),
            description = stringResource(R.string.environment_discard_description),
            confirmLabel = stringResource(R.string.provider_discard),
            dismissLabel = stringResource(R.string.provider_keep_editing),
            destructive = true,
            onConfirm = {
                confirmingDiscard = false
                viewModel.discardEdits()
                onBack()
            },
            onDismiss = { confirmingDiscard = false },
        )
    }
}

/** Tells in [snackbar] that the environment was [saved], then calls [onDismiss]. */
@Composable
private fun SavedSnackbar(saved: Boolean, snackbar: SnackbarHostState, onDismiss: () -> Unit) {
    val message = stringResource(R.string.environment_saved)
    val dismiss by rememberUpdatedState(onDismiss)
    LaunchedEffect(saved, message) {
        if (!saved) return@LaunchedEffect
        snackbar.showSnackbar(message, duration = SnackbarDuration.Short)
        dismiss()
    }
}
