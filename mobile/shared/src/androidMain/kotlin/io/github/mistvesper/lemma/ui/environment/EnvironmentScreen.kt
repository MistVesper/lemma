package io.github.mistvesper.lemma.ui.environment

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaSnackbarHost
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.LoadFailure
import io.github.mistvesper.lemma.ui.components.SaveBar
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.environment_description
import lemma.mobile.shared.generated.resources.environment_saved
import lemma.mobile.shared.generated.resources.provider_unsaved_changes
import lemma.mobile.shared.generated.resources.settings_environment
import org.jetbrains.compose.resources.stringResource

/**
 * The page of the environment of the commands the tools run, with a save bar while it is edited.
 */
@Composable
internal fun EnvironmentScreen(
    viewModel: EnvironmentViewModel,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val snackbar = remember { SnackbarHostState() }
    SavedSnackbar(viewModel.justSaved, snackbar, viewModel::dismissSaved)

    Column(modifier = modifier.fillMaxSize().background(LemmaTheme.colors.background)) {
        LemmaTopBar(title = stringResource(Res.string.settings_environment), onBack = onBack)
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
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalArrangement = Arrangement.spacedBy(24.dp),
                    ) {
                        Text(
                            text = stringResource(Res.string.environment_description),
                            style = LemmaTheme.typography.body,
                            color = LemmaTheme.colors.mutedForeground,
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
                contentColor = LemmaTheme.colors.foreground,
                modifier = Modifier.align(Alignment.BottomCenter),
            )
        }
        if (viewModel.dirty) {
            SaveBar(
                message = stringResource(Res.string.provider_unsaved_changes),
                busy = viewModel.saving,
                onSave = viewModel::save,
                onCancel = viewModel::discardEdits,
            )
        }
    }
}

/** Tells in [snackbar] that the environment was [saved], then calls [onDismiss]. */
@Composable
private fun SavedSnackbar(saved: Boolean, snackbar: SnackbarHostState, onDismiss: () -> Unit) {
    val message = stringResource(Res.string.environment_saved)
    val dismiss by rememberUpdatedState(onDismiss)
    LaunchedEffect(saved, message) {
        if (!saved) return@LaunchedEffect
        snackbar.showSnackbar(message, duration = SnackbarDuration.Short)
        dismiss()
    }
}
