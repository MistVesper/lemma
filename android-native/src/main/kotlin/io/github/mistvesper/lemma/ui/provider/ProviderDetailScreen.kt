package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.ui.components.ProviderEnabledRow
import io.github.mistvesper.lemma.ui.components.commitOnFocusLeave
import io.github.mistvesper.lemma.ui.components.label
import io.github.mistvesper.lemma.ui.components.settingsCard

/**
 * The page of one endpoint of a built-in or custom provider; [onOpenEndpoint] receives the ID of an
 * endpoint added to the same provider.
 */
@Composable
internal fun ProviderDetailScreen(
    viewModel: ProviderDetailViewModel,
    onBack: () -> Unit,
    onOpenEndpoint: (String) -> Unit,
    onEditModel: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val provider = viewModel.provider
    val endpoint = viewModel.endpoint
    var confirming by rememberSaveable { mutableStateOf<ProviderRemoval?>(null) }

    ProviderDetailFrame(
        title = provider.name,
        subtitle = endpoint.apiFormat.label(),
        autoSave = viewModel.autoSave,
        onBack = onBack,
        modifier = modifier,
        errors = viewModel.errors,
        actions = {
            ProviderActionsMenu(
                provider = provider,
                onRename = viewModel.rename::open,
                onAddFormat = viewModel::offerFormats,
                onRemove = { confirming = it },
            )
        },
    ) {
        ProviderEnabledRow(
            enabled = endpoint.enabled,
            onChange = viewModel::setEnabled,
            modifier = Modifier.settingsCard(),
            interactionEnabled = endpoint.enabled || viewModel.canEnable,
            hint =
                if (viewModel.canEnable) null
                else stringResource(R.string.provider_enable_needs_key),
            identifier = endpoint.id,
        )
        ProviderFormCard {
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
                enabled = viewModel.canEnable,
                onPickModel = { viewModel.pickedCheckModel = it },
                onCheck = viewModel::check,
            )
        }
        ModelList(
            models = endpoint.models,
            apiFormat = endpoint.apiFormat,
            baseUrl = endpoint.baseUrl,
            fetching = viewModel.fetchState is ModelFetchState.Fetching,
            addingModels = viewModel.addingModels,
            saveFailure = viewModel.modelSaveFailure,
            onFetch = viewModel::fetchModels,
            onAdd = viewModel::addModel,
            onEdit = onEditModel,
            onRemove = viewModel::removeModel,
            onEnabledChange = viewModel::setModelEnabled,
        )
    }

    AddFormatSheet(addition = viewModel.formats, onOpenEndpoint = onOpenEndpoint)
    RenameProviderDialog(identifier = provider.id, rename = viewModel.rename)
    confirming?.let { removal ->
        ProviderRemovalDialog(
            removal = removal,
            apiFormat = endpoint.apiFormat,
            onConfirm = {
                confirming = null
                when (removal) {
                    ProviderRemoval.Reset -> viewModel.reset()
                    ProviderRemoval.Format -> viewModel.removeFormat()
                    ProviderRemoval.Provider -> viewModel.delete()
                }
            },
            onDismiss = { confirming = null },
        )
    }
    when (val fetch = viewModel.fetchState) {
        ModelFetchState.Idle,
        ModelFetchState.Fetching,
        is ModelFetchState.Failed -> Unit
        is ModelFetchState.Picking ->
            FetchModelsDialog(
                remote = fetch.remote,
                existing = endpoint.models.map { it.id },
                onAdd = viewModel::addFetched,
                onDismiss = viewModel::dismissFetched,
            )
    }
}
