package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.ui.components.LemmaConfirmDialog
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenu
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenuItem
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.ProviderEnabledRow
import io.github.mistvesper.lemma.ui.components.commitOnFocusLeave
import io.github.mistvesper.lemma.ui.components.settingsCard

/** The page of one custom provider. */
@Composable
internal fun ProviderDetailScreen(
    viewModel: ProviderDetailViewModel,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val provider = viewModel.provider
    val endpoint = viewModel.endpoint
    var menuOpen by remember { mutableStateOf(false) }
    var confirmingDelete by rememberSaveable { mutableStateOf(false) }

    ProviderDetailFrame(
        title = provider.name,
        autoSave = viewModel.autoSave,
        onBack = onBack,
        modifier = modifier,
        error = viewModel.error,
        actions = {
            Box {
                LemmaIconButton(
                    icon = R.drawable.icon_ellipsis_vertical,
                    contentDescription = stringResource(R.string.session_actions),
                    onClick = { menuOpen = true },
                )
                LemmaDropdownMenu(expanded = menuOpen, onDismiss = { menuOpen = false }) {
                    LemmaDropdownMenuItem(
                        title = stringResource(R.string.provider_settings_title),
                        icon = R.drawable.icon_settings,
                        onClick = {
                            menuOpen = false
                            viewModel.openSettings()
                        },
                    )
                    LemmaDropdownMenuItem(
                        title = stringResource(R.string.provider_delete_provider),
                        icon = R.drawable.icon_trash_2,
                        destructive = true,
                        onClick = {
                            menuOpen = false
                            confirmingDelete = true
                        },
                    )
                }
            }
        },
    ) {
        ProviderEnabledRow(
            enabled = endpoint.enabled,
            onChange = viewModel::setEnabled,
            modifier = Modifier.settingsCard(),
        )
        ProviderFormCard {
            ProviderFormatField(
                provider = provider,
                apiFormat = endpoint.apiFormat,
                onOpen = viewModel::openEndpoint,
            )
            ProviderConnectionFields(
                apiFormat = endpoint.apiFormat,
                apiKey = viewModel.apiKey,
                onApiKeyChange = { viewModel.apiKey = it },
                baseUrl = viewModel.baseUrl,
                onBaseUrlChange = viewModel::changeBaseUrl,
                baseUrlError = viewModel.baseUrlError?.text(),
                apiPath = viewModel.apiPath,
                onApiPathChange = { viewModel.apiPath = it },
                modifier = Modifier.commitOnFocusLeave(viewModel.autoSave::commit),
                onDone = viewModel.autoSave::commit,
            )
            ConnectionCheck(
                models = endpoint.models.map { it.id },
                model = viewModel.checkModel,
                result = viewModel.checkResult,
                enabled = true,
                onPickModel = { viewModel.pickedCheckModel = it },
                onCheck = viewModel::check,
            )
        }
        ModelList(
            models = endpoint.models,
            fetching = viewModel.fetching,
            onFetch = viewModel::fetchModels,
            onAdd = viewModel::addModel,
            onRemove = viewModel::removeModel,
            onToolCallingChange = viewModel::setToolCalling,
        )
    }

    viewModel.nameDraft?.let { name ->
        ProviderSettingsDialog(
            identifier = provider.id,
            name = name,
            onNameChange = { viewModel.nameDraft = it },
            error = viewModel.nameError,
            saveEnabled = viewModel.nameChanged && !viewModel.renaming,
            onSave = viewModel::saveName,
            onDismiss = viewModel::closeSettings,
        )
    }
    if (confirmingDelete) {
        LemmaConfirmDialog(
            title = stringResource(R.string.provider_delete_title),
            description = stringResource(R.string.provider_delete_description),
            confirmLabel = stringResource(R.string.common_delete),
            dismissLabel = stringResource(R.string.common_cancel),
            destructive = true,
            onConfirm = {
                confirmingDelete = false
                viewModel.delete()
            },
            onDismiss = { confirmingDelete = false },
        )
    }
    viewModel.fetched?.let { remote ->
        FetchModelsDialog(
            remote = remote,
            existing = endpoint.models.map { it.id },
            onAdd = viewModel::addFetched,
            onDismiss = viewModel::dismissFetched,
        )
    }
}
