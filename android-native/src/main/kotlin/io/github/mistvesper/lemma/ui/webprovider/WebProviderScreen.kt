package io.github.mistvesper.lemma.ui.webprovider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.WebFunction
import io.github.mistvesper.lemma.core.WebProvider
import io.github.mistvesper.lemma.core.WebProviderKind
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.AutoSavePage
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaPasswordField
import io.github.mistvesper.lemma.ui.components.LemmaSettingsGroup
import io.github.mistvesper.lemma.ui.components.LoadFailure
import io.github.mistvesper.lemma.ui.components.ProviderEnabledRow
import io.github.mistvesper.lemma.ui.components.commitOnFocusLeave
import io.github.mistvesper.lemma.ui.components.settingsCard

/** The page of the web search and fetch backends; each key saves once the focus leaves it. */
@Composable
internal fun WebProviderScreen(
    viewModel: WebProviderViewModel,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    AutoSavePage(
        title = stringResource(R.string.settings_web),
        autoSave = viewModel.autoSave,
        discardDescription = stringResource(R.string.provider_discard_desc),
        onBack = onBack,
        modifier = modifier,
    ) {
        when (val state = viewModel.state) {
            WebProviderState.Loading ->
                CircularProgressIndicator(
                    color = LemmaTheme.colors.brand,
                    modifier = Modifier.align(Alignment.Center),
                )
            is WebProviderState.Error ->
                LoadFailure(
                    notice = state.notice,
                    onRetry = viewModel::retry,
                    modifier = Modifier.padding(24.dp),
                )
            is WebProviderState.Ready ->
                Column(
                    modifier =
                        Modifier.fillMaxSize()
                            .verticalScroll(rememberScrollState())
                            .navigationBarsPadding()
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(24.dp),
                ) {
                    LemmaSettingsGroup(
                        label = stringResource(R.string.provider_web_backends),
                        description = stringResource(R.string.provider_web_backends_desc),
                    ) {
                        val backends =
                            state.providers.sortedBy { it.kind == WebProviderKind.NATIVE }
                        Column(modifier = Modifier.fillMaxWidth().settingsCard()) {
                            backends.forEachIndexed { index, provider ->
                                if (index > 0) HorizontalDivider(color = LemmaTheme.colors.border)
                                WebProviderBackend(
                                    provider = provider,
                                    apiKey = viewModel.apiKey(provider.id),
                                    canEnable = viewModel.canEnable(provider.id),
                                    onEnabledChange = { viewModel.setEnabled(provider.id, it) },
                                    onApiKeyChange = { viewModel.setApiKey(provider.id, it) },
                                    onCommitApiKey = viewModel.autoSave::commit,
                                )
                            }
                        }
                    }
                    WebProviderOrder(
                        title = stringResource(R.string.provider_web_search_order),
                        description = stringResource(R.string.provider_web_search_order_desc),
                        providers = viewModel.searchProviders,
                        onMove = { id, direction ->
                            viewModel.move(
                                WebFunction.SEARCH,
                                id,
                                direction,
                            )
                        },
                    )
                    WebProviderOrder(
                        title = stringResource(R.string.provider_web_fetch_order),
                        description = stringResource(R.string.provider_web_fetch_order_desc),
                        providers = viewModel.fetchProviders,
                        onMove = { id, direction ->
                            viewModel.move(
                                WebFunction.FETCH,
                                id,
                                direction,
                            )
                        },
                    )
                }
        }
    }
}

@Composable
private fun WebProviderBackend(
    provider: WebProvider,
    apiKey: String,
    canEnable: Boolean,
    onEnabledChange: (Boolean) -> Unit,
    onApiKeyChange: (String) -> Unit,
    onCommitApiKey: () -> Unit,
) {
    val isNative = provider.kind == WebProviderKind.NATIVE
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            text = provider.name,
            style = LemmaTheme.typography.title,
            color = LemmaTheme.colors.text,
            modifier = Modifier.padding(start = 16.dp, top = 16.dp, end = 16.dp),
        )
        ProviderEnabledRow(
            enabled = provider.enabled,
            onChange = onEnabledChange,
            interactionEnabled = provider.enabled || canEnable,
            hint = if (canEnable) null else stringResource(R.string.provider_enable_needs_key),
            label = stringResource(R.string.provider_enable_web_provider, provider.name),
        )
        if (isNative) {
            Text(
                text = stringResource(R.string.provider_web_native_desc),
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.textSecondary,
                modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 16.dp),
            )
        } else {
            LemmaField(
                label = stringResource(R.string.provider_api_key),
                description = stringResource(R.string.provider_api_key_desc),
                modifier =
                    Modifier.padding(start = 16.dp, end = 16.dp, bottom = 16.dp)
                        .commitOnFocusLeave(onCommitApiKey),
            ) {
                LemmaPasswordField(
                    value = apiKey,
                    onValueChange = onApiKeyChange,
                    placeholder = stringResource(R.string.provider_api_key_placeholder),
                    onDone = onCommitApiKey,
                )
            }
        }
    }
}
