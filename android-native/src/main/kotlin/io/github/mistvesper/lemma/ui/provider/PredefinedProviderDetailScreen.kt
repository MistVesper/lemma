package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaPasswordField
import io.github.mistvesper.lemma.ui.components.ProviderEnabledRow
import io.github.mistvesper.lemma.ui.components.commitOnFocusLeave
import io.github.mistvesper.lemma.ui.components.settingsCard

@Composable
internal fun PredefinedProviderDetailScreen(
    viewModel: PredefinedProviderDetailViewModel,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val provider = viewModel.provider
    ProviderDetailFrame(
        title = provider.name,
        autoSave = viewModel.autoSave,
        onBack = onBack,
        modifier = modifier,
    ) {
        ProviderFormCard {
            LemmaField(
                label = stringResource(R.string.provider_api_key),
                description = stringResource(R.string.provider_api_key_desc),
                modifier = Modifier.commitOnFocusLeave(viewModel.autoSave::commit),
            ) {
                LemmaPasswordField(
                    value = viewModel.apiKey,
                    onValueChange = { viewModel.apiKey = it },
                    placeholder = stringResource(R.string.provider_api_key_placeholder),
                    onDone = viewModel.autoSave::commit,
                )
            }
        }
        ProviderEnabledRow(
            enabled = provider.enabled,
            onChange = viewModel::setEnabled,
            modifier = Modifier.settingsCard(),
            interactionEnabled = provider.enabled || viewModel.canEnable,
            hint =
                if (viewModel.canEnable) null
                else stringResource(R.string.provider_enable_needs_key),
        )
        ProviderFormCard {
            ProviderFormatField(provider = provider, onSwitch = viewModel::switchFormat)
            ConnectionCheck(
                models = provider.models.map { it.id },
                model = viewModel.checkModel,
                result = viewModel.checkResult,
                enabled = viewModel.canEnable,
                onPickModel = { viewModel.pickedCheckModel = it },
                onCheck = viewModel::check,
            )
        }
        PredefinedModelList(models = provider.models)
    }
}
