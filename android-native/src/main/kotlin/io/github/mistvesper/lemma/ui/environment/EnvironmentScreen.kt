package io.github.mistvesper.lemma.ui.environment

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.AutoSavePage
import io.github.mistvesper.lemma.ui.components.LoadFailure

/**
 * The page of the environment of the commands the tools run. Choosing a shell and removing a row
 * save at once, a row once the focus leaves it.
 */
@Composable
internal fun EnvironmentScreen(
    viewModel: EnvironmentViewModel,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    AutoSavePage(
        title = stringResource(R.string.settings_environment),
        autoSave = viewModel.autoSave,
        discardDescription = stringResource(R.string.environment_discard_description),
        onBack = onBack,
        modifier = modifier,
    ) {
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
                            .navigationBarsPadding()
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(24.dp),
                ) {
                    val draft = viewModel.draft
                    Text(
                        text = stringResource(R.string.environment_description),
                        style = LemmaTheme.typography.body,
                        color = LemmaTheme.colors.textSecondary,
                    )
                    ShellSection(
                        available = state.saved.availableShells,
                        shell = draft.shell,
                        error = draft.shellError,
                        onSelect = viewModel::selectShell,
                    )
                    PathSection(
                        paths = draft.paths,
                        onAdd = viewModel::addPath,
                        onPathChange = viewModel::changePath,
                        onCommit = viewModel.autoSave::commit,
                        onRemove = viewModel::removePath,
                    )
                    VariableSection(
                        variables = draft.variables,
                        onAdd = viewModel::addVariable,
                        onKeyChange = viewModel::changeVariableKey,
                        onValueChange = viewModel::changeVariableValue,
                        onCommit = viewModel.autoSave::commit,
                        onRemove = viewModel::removeVariable,
                    )
                }
        }
    }
}
