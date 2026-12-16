package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.mistvesper.lemma.ui.components.LemmaConfirmDialog
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenu
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenuItem
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.ProviderEnabledRow
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.common_cancel
import lemma.mobile.shared.generated.resources.common_delete
import lemma.mobile.shared.generated.resources.icon_ellipsis_vertical
import lemma.mobile.shared.generated.resources.icon_settings
import lemma.mobile.shared.generated.resources.icon_trash_2
import lemma.mobile.shared.generated.resources.provider_api_format
import lemma.mobile.shared.generated.resources.provider_api_format_desc
import lemma.mobile.shared.generated.resources.provider_delete_description
import lemma.mobile.shared.generated.resources.provider_delete_provider
import lemma.mobile.shared.generated.resources.provider_delete_title
import lemma.mobile.shared.generated.resources.provider_more_actions
import lemma.mobile.shared.generated.resources.provider_settings_title
import org.jetbrains.compose.resources.stringResource

/** The page of one provider; leaving it with unsaved connection changes asks to discard them. */
@Composable
internal fun ProviderDetailScreen(
    viewModel: ProviderDetailViewModel,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val provider = viewModel.provider
    var menuOpen by remember { mutableStateOf(false) }
    var confirmingDelete by rememberSaveable { mutableStateOf(false) }

    ProviderDetailFrame(
        title = provider.name,
        error = viewModel.error,
        dirty = viewModel.dirty,
        saving = viewModel.saving,
        saveEnabled = viewModel.baseUrlValid,
        onSave = viewModel::save,
        onDiscard = viewModel::discardEdits,
        onBack = onBack,
        modifier = modifier,
        actions = {
            Box {
                LemmaIconButton(
                    icon = Res.drawable.icon_ellipsis_vertical,
                    contentDescription = stringResource(Res.string.provider_more_actions),
                    onClick = { menuOpen = true },
                )
                LemmaDropdownMenu(expanded = menuOpen, onDismiss = { menuOpen = false }) {
                    LemmaDropdownMenuItem(
                        title = stringResource(Res.string.provider_settings_title),
                        icon = Res.drawable.icon_settings,
                        onClick = {
                            menuOpen = false
                            viewModel.openSettings()
                        },
                    )
                    LemmaDropdownMenuItem(
                        title = stringResource(Res.string.provider_delete_provider),
                        icon = Res.drawable.icon_trash_2,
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
        ProviderEnabledRow(enabled = provider.enabled, onChange = viewModel::setEnabled)
        LemmaField(
            label = stringResource(Res.string.provider_api_format),
            description = stringResource(Res.string.provider_api_format_desc),
        ) {
            ApiFormatPicker(
                apiFormat = provider.apiFormat,
                options = listOf(provider.apiFormat),
                onSelect = {},
                enabled = false,
            )
        }
        ProviderConnectionFields(
            apiFormat = provider.apiFormat,
            apiKey = viewModel.apiKey,
            onApiKeyChange = { viewModel.apiKey = it },
            baseUrl = viewModel.baseUrl,
            onBaseUrlChange = { viewModel.baseUrl = it },
            apiPath = viewModel.apiPath,
            onApiPathChange = { viewModel.apiPath = it },
        )
        ConnectionCheck(
            models = provider.modelsList.map { it.id },
            model = viewModel.checkModel,
            result = viewModel.checkResult,
            enabled = !viewModel.dirty && viewModel.baseUrlValid,
            onPickModel = { viewModel.pickedCheckModel = it },
            onCheck = viewModel::check,
        )
        ModelList(
            models = provider.modelsList,
            fetching = viewModel.fetching,
            fetchEnabled = !viewModel.dirty,
            onFetch = viewModel::fetchModels,
            onAdd = viewModel::addModel,
            onRemove = viewModel::removeModel,
            onToolCallingChange = viewModel::setToolCalling,
        )
    }

    viewModel.nameDraft?.let { name ->
        ProviderSettingsDialog(
            identifier = provider.identifier,
            name = name,
            onNameChange = { viewModel.nameDraft = it },
            error = viewModel.nameError?.text(),
            saveEnabled = viewModel.nameChanged && !viewModel.renaming,
            onSave = viewModel::saveName,
            onDismiss = viewModel::closeSettings,
        )
    }
    if (confirmingDelete) {
        LemmaConfirmDialog(
            title = stringResource(Res.string.provider_delete_title),
            description = stringResource(Res.string.provider_delete_description),
            confirmLabel = stringResource(Res.string.common_delete),
            dismissLabel = stringResource(Res.string.common_cancel),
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
            existing = provider.modelsList.map { it.id },
            onAdd = viewModel::addFetched,
            onDismiss = viewModel::dismissFetched,
        )
    }
}
