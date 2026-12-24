package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaPasswordField
import io.github.mistvesper.lemma.ui.components.ProviderEnabledRow
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.provider_api_key
import lemma.mobile.shared.generated.resources.provider_api_key_desc
import lemma.mobile.shared.generated.resources.provider_api_key_placeholder
import lemma.mobile.shared.generated.resources.provider_enable_needs_key
import org.jetbrains.compose.resources.stringResource

@Composable
internal fun PredefinedProviderDetailScreen(
    viewModel: PredefinedProviderDetailViewModel,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val provider = viewModel.provider
    ProviderDetailFrame(
        title = provider.name,
        error = viewModel.error,
        dirty = viewModel.dirty,
        saving = viewModel.saving,
        onSave = viewModel::save,
        onDiscard = viewModel::discardEdits,
        onBack = onBack,
        modifier = modifier,
    ) {
        LemmaField(
            label = stringResource(Res.string.provider_api_key),
            description = stringResource(Res.string.provider_api_key_desc),
        ) {
            LemmaPasswordField(
                value = viewModel.apiKey,
                onValueChange = { viewModel.apiKey = it },
                placeholder = stringResource(Res.string.provider_api_key_placeholder),
            )
        }
        ProviderEnabledRow(
            enabled = provider.enabled,
            onChange = viewModel::setEnabled,
            interactionEnabled = provider.enabled || viewModel.canEnable,
            hint =
                if (viewModel.canEnable) null
                else stringResource(Res.string.provider_enable_needs_key),
        )
        ProviderFormatField(provider = provider, onSwitch = viewModel::switchFormat)
        ConnectionCheck(
            models = provider.models.map { it.id },
            model = viewModel.checkModel,
            result = viewModel.checkResult,
            enabled = !viewModel.dirty && provider.apiKey.isNotBlank(),
            onPickModel = { viewModel.pickedCheckModel = it },
            onCheck = viewModel::check,
        )
        PredefinedModelList(models = provider.models)
    }
}
